//! Climbers' jumps across cliffs.
//!
//! A climber can't stand on a cliff. It walks to the edge, crouches, crosses in the air and
//! lands on the other side, and that's its sprite's own jump: how far from the edge it takes
//! off and lands, and how long each part takes, is worked out from its frames
//! (`art/jumps.toml`, which the client writes and checks: `jumps::table`), whatever the
//! unit's speed. Henry passed how they look in the movement demo on 2026-12-05
//! (`design/sprite-sheets.md`, sections 4 and 5).
//!
//! *Claude's choices*, for what the pictures leave open (2026-12-25): once it has set off, a
//! jump runs to its end. In the middle of one a unit isn't pushed, strikes nothing, casts
//! nothing and changes into nothing, and an order it's given waits till it has landed; it can
//! be hit, as the walker it is. In the air it's over whoever is under it. On the ground at
//! either end it stands fast, and others make room for it.
//!
//! **Which cliffs.** One that's a clean face, a tile thick, with land on both sides: a corner
//! has no way over, nor has a cliff over water, nor the side of a ramp. The height is an
//! illusion: a cliff is drawn a tile tall, so a jump down an east or west face also moves a
//! tile south, and one up it a tile north, and the face must go on a tile further south. A
//! cliff that faces north shows no face and has no tile of its own: the jump crosses the
//! edge, to or from the low ground right behind it.

use crate::map::{Map, Tile};
use crate::terrain::{Layer, Pos, SUB, TILE, WALK, can_enter, isqrt, short_of_lines};

/// Which way a cliff faces: the side its low ground is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// A tile-tall rock face, the plateau to the north.
    South,
    /// No face: the plateau's edge, with the low ground behind it.
    North,
    /// A one-tile column of face, the plateau to the west.
    East,
    West,
}

/// A way across a cliff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crossing {
    pub face: Face,
    /// Down off the cliff, or up it.
    pub down: bool,
    /// The cliff's tile; for one facing north, the tile of low ground behind the edge.
    pub tile: (i32, i32),
}

impl Crossing {
    /// Its way over the ground, in tiles.
    pub fn dir(&self) -> (i32, i32) {
        match (self.face, self.down) {
            (Face::South, true) | (Face::North, false) => (0, 1),
            (Face::South, false) | (Face::North, true) => (0, -1),
            (Face::East, true) | (Face::West, false) => (1, 0),
            (Face::East, false) | (Face::West, true) => (-1, 0),
        }
    }

    /// The facing it jumps in: S, E, N or W, of the eight a unit is drawn in (S, SE, E and so
    /// on round).
    pub fn facing(&self) -> usize {
        match self.dir() {
            (0, 1) => 0,
            (1, 0) => 2,
            (0, -1) => 4,
            _ => 6,
        }
    }

    /// Whether it goes north or south.
    pub fn vertical(&self) -> bool {
        matches!(self.face, Face::South | Face::North)
    }

    /// The tiles right beside the cliff that it goes from and to.
    fn ends(&self) -> ((i32, i32), (i32, i32)) {
        let (x, y) = self.tile;
        let (high, low) = match self.face {
            Face::South => ((x, y - 1), (x, y + 1)),
            Face::North => ((x, y + 1), (x, y)),
            Face::East => ((x - 1, y), (x + 1, y + 1)),
            Face::West => ((x + 1, y), (x - 1, y + 1)),
        };
        if self.down { (high, low) } else { (low, high) }
    }

    /// The cliff's near and far edges along its way, in sub-pixels.
    fn edges(&self) -> (i32, i32) {
        let (dx, dy) = self.dir();
        let t = if self.vertical() { self.tile.1 } else { self.tile.0 };
        match self.face {
            Face::North => ((t + 1) * TILE, (t + 1) * TILE),
            _ if dx + dy > 0 => (t * TILE, (t + 1) * TILE),
            _ => ((t + 1) * TILE, t * TILE),
        }
    }
}

/// Every cliff on a map that can be jumped, one way of the two for each: a clean face.
pub fn faces(map: &Map, heights: &[u8]) -> Vec<Crossing> {
    let (w, h) = (map.width() as i32, map.height() as i32);
    let land = |x: i32, y: i32, height: u8| {
        x >= 0 && y >= 0 && x < w && y < h && {
            let t = map.tile(x as usize, y as usize);
            can_enter(t, WALK) && t != Tile::Ramp && heights[(y * w + x) as usize] == height
        }
    };
    let cliff = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && map.tile(x as usize, y as usize) == Tile::Cliff;
    let (high, low) = (|x: i32, y: i32| land(x, y, 2), |x: i32, y: i32| land(x, y, 0));
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let face = if cliff(x, y) {
                if high(x, y - 1) && low(x, y + 1) {
                    Face::South
                } else if high(x - 1, y) && low(x + 1, y) && low(x + 1, y + 1) && cliff(x, y + 1) {
                    Face::East
                } else if high(x + 1, y) && low(x - 1, y) && low(x - 1, y + 1) && cliff(x, y + 1) {
                    Face::West
                } else {
                    continue;
                }
            } else if low(x, y) && high(x, y + 1) {
                Face::North
            } else {
                continue;
            };
            out.push(Crossing { face, down: true, tile: (x, y) });
        }
    }
    out
}

/// A jump that units on a layer can make: the crossing, and the tiles it goes between. One
/// that needs room round it can't stand right beside a cliff, so it goes from a tile further
/// back and to one further on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hop {
    pub crossing: Crossing,
    pub from: (i32, i32),
    pub to: (i32, i32),
}

impl Hop {
    /// What it costs in a flow field, ten to a tile: how far it goes, and a tile for the time
    /// it takes. So a unit walks where that's about as short. (It's an odd number, and a step's
    /// is even: a way with a jump in it is never just as short as one without.)
    pub fn cost(&self) -> u32 {
        let (dx, dy) = ((self.to.0 - self.from.0) as i64, (self.to.1 - self.from.1) as i64);
        (isqrt(((dx * dx + dy * dy) * 100) as u64) as u32 + 10) | 1
    }
}

/// The jumps units on a layer can make as things stand. Each can be made both ways.
#[derive(Clone, Debug, Default)]
pub struct Hops {
    /// In the order of the tiles they're from.
    list: Vec<Hop>,
    /// For each tile, where its own begin in the list, and one more for the end; empty when
    /// there are none anywhere.
    first: Vec<u32>,
}

impl Hops {
    /// Those over some faces, on a layer.
    pub fn over(faces: &[Crossing], layer: &Layer) -> Hops {
        let c = layer.clear;
        let mut list: Vec<Hop> = Vec::new();
        for &face in faces {
            for down in [true, false] {
                let crossing = Crossing { down, ..face };
                let ((ax, ay), (bx, by)) = crossing.ends();
                let (dx, dy) = crossing.dir();
                let (from, to) = ((ax - dx * c, ay - dy * c), (bx + dx * c, by + dy * c));
                if layer.open(from.0, from.1) && layer.open(to.0, to.1) {
                    list.push(Hop { crossing, from, to });
                }
            }
        }
        if list.is_empty() {
            return Hops::default();
        }
        let at = |h: &Hop| (h.from.1 * layer.w + h.from.0) as usize;
        list.sort_by_key(at);
        let mut first = vec![0u32; (layer.w * layer.h) as usize + 1];
        for h in &list {
            first[at(h) + 1] += 1;
        }
        for i in 1..first.len() {
            first[i] += first[i - 1];
        }
        Hops { list, first }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Those from a tile, by its place in the map.
    pub fn from(&self, tile: usize) -> &[Hop] {
        if self.first.is_empty() { &[] } else { &self.list[self.first[tile] as usize..self.first[tile + 1] as usize] }
    }

    pub fn all(&self) -> &[Hop] {
        &self.list
    }
}

/// How a sprite makes one of the jumps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Leap {
    /// How far short of the cliff it takes off, and how far past it lands, in pixels: under 0
    /// is over it, for one whose feet are far ahead of its middle or behind it.
    pub take: i32,
    pub land: i32,
    /// How long it crouches, is in the air and takes to land, in ticks.
    pub crouch: u32,
    pub air: u32,
    pub settle: u32,
}

/// How a sprite makes each of them. A jump over a cliff that faces west is the same as over
/// one that faces east, turned round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Leaps {
    /// Off and up a cliff that faces south, east and north (`NAMES`).
    pub leaps: [Leap; 6],
}

impl Leaps {
    pub const NAMES: [&str; 6] = ["south_down", "south_up", "east_down", "east_up", "north_down", "north_up"];

    pub fn of(&self, c: &Crossing) -> &Leap {
        let face = match c.face {
            Face::South => 0,
            Face::East | Face::West => 1,
            Face::North => 2,
        };
        &self.leaps[2 * face + !c.down as usize]
    }
}

/// What part of a jump a unit is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The last of the way to where it takes off: for one that can't stand so near a cliff.
    Approach,
    Crouch,
    Air,
    Settle,
    /// On from where it landed to where it can stand.
    Out,
}

/// A jump that's under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Jump {
    pub crossing: Crossing,
    /// Where it was as it set off, where it takes off and lands, and where it ends up.
    from: Pos,
    pub take: Pos,
    pub land: Pos,
    pub out: Pos,
    /// How long each part takes, in ticks, in the order of `Part`.
    parts: [u32; 5],
    /// How many ticks of it have gone by.
    pub ticks: u32,
}

const PARTS: [Part; 5] = [Part::Approach, Part::Crouch, Part::Air, Part::Settle, Part::Out];

/// Where a unit in a hop's tile takes off and lands: straight across from where it is.
fn spots(hop: &Hop, leap: &Leap, clear: i32, pos: Pos) -> (Pos, Pos) {
    let c = &hop.crossing;
    let (dx, dy) = c.dir();
    let sgn = dx + dy;
    let (near, far) = c.edges();
    // (No further from the cliff than the tiles it goes between, which are open, are wide.)
    let most = (clear + 1) * TILE - SUB;
    let reach = |px: i32| (px * SUB).clamp(SUB - TILE, most);
    // (Nothing stands exactly on the line between two tiles: a sub-pixel off it.)
    let off = |v: i32, by: i32| if v.rem_euclid(TILE) == 0 { v + by } else { v };
    let (take, land) = (off(near - sgn * reach(leap.take), -sgn), off(far + sgn * reach(leap.land), sgn));
    if c.vertical() {
        (Pos::new(pos.x, take), Pos::new(pos.x, land))
    } else {
        (Pos::new(take, pos.y), Pos::new(land, pos.y + if c.down { TILE } else { -TILE }))
    }
}

/// Where a unit in a hop's tile takes off.
pub fn takeoff(hop: &Hop, leap: &Leap, clear: i32, pos: Pos) -> Pos {
    spots(hop, leap, clear, pos).0
}

/// A place part of the way from one to another, never exactly on the line between two tiles.
fn between(a: Pos, b: Pos, k: u32, n: u32) -> Pos {
    let part = |a: i32, b: i32| a + ((b - a) as i64 * k as i64 / n.max(1) as i64) as i32;
    short_of_lines(a, Pos::new(part(a.x, b.x), part(a.y, b.y)))
}

impl Jump {
    /// One from where a unit is in the hop's tile, that walks so many sub-pixels a tick.
    pub fn new(hop: &Hop, leap: &Leap, clear: i32, pos: Pos, speed: i64) -> Jump {
        let (take, land) = spots(hop, leap, clear, pos);
        // Where it can stand: in the tile the hop goes to, if it didn't land there.
        let (dx, dy) = hop.crossing.dir();
        let inside = |v: i32, t: i32, d: i32| if d > 0 { v.max(t * TILE + 2 * SUB) } else { v.min((t + 1) * TILE - 2 * SUB) };
        let out = if hop.crossing.vertical() { Pos::new(land.x, inside(land.y, hop.to.1, dy)) } else { Pos::new(inside(land.x, hop.to.0, dx), land.y) };
        let walk = |a: Pos, b: Pos| ((a.dist(b) + speed - 1) / speed.max(1)) as u32;
        Jump { crossing: hop.crossing, from: pos, take, land, out, parts: [walk(pos, take), leap.crouch, leap.air, leap.settle, walk(land, out)], ticks: 0 }
    }

    /// The part it's in, how many ticks of that have gone by, this one with them, and how
    /// many there are.
    pub fn part(&self) -> (Part, u32, u32) {
        let mut before = 0;
        for (part, n) in PARTS.into_iter().zip(self.parts) {
            if self.ticks <= before + n && n > 0 {
                return (part, self.ticks.saturating_sub(before), n);
            }
            before += n;
        }
        (Part::Out, 1, 1)
    }

    pub fn in_air(&self) -> bool {
        self.part().0 == Part::Air
    }

    pub fn over(&self) -> bool {
        self.ticks >= self.parts.iter().sum()
    }

    /// Where it is over the ground.
    pub fn at(&self) -> Pos {
        let (part, k, n) = self.part();
        match part {
            Part::Approach => between(self.from, self.take, k, n),
            Part::Crouch => self.take,
            Part::Air => between(self.take, self.land, k, n),
            Part::Settle => self.land,
            Part::Out => between(self.land, self.out, k, n),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{CLIMB, FAR, field_at, flow_field};
    use crate::world::{UnitKind, World};

    /// A plateau with no ramp: low ground all round it, a face to the south, east and west, and
    /// its bare edge to the north. The same west to east as east to west.
    const PLATEAU: &str = "\
................
................
................
................
................
....#''''''#....
....#''''''#....
....#''''''#....
....#''''''#....
....#''''''#....
....#''''''#....
....########....
................
................
................
................
................
";
    const MIDDLE: Pos = Pos::new(8 * TILE - 1, 8 * TILE - TILE / 2);

    fn world(form: &crate::art::Form) -> World {
        let kind = UnitKind {
            id: form.name.clone(),
            name: form.name.clone(),
            radius: form.radius as i32 * SUB,
            speed: 3 * TILE / 24,
            mask: WALK | CLIMB,
            layer: 0,
            leaps: form.leaps,
        };
        World::new(Map::parse(PLATEAU).unwrap(), vec![kind])
    }

    fn climbers() -> impl Iterator<Item = &'static crate::art::Form> {
        crate::art::forms().iter().filter(|f| !f.air)
    }

    /// Every ground sprite gets up and down each side of a plateau that has no ramp, in one jump
    /// each way, by its own numbers; and it's never on a cliff but in the middle of one.
    #[test]
    fn every_climber_jumps_up_and_down_each_side() {
        let from = [(8, 14, Face::South), (8, 1, Face::North), (14, 8, Face::East), (1, 8, Face::West)];
        for form in climbers() {
            for (x, y, face) in from {
                let mut w = world(form);
                let id = w.spawn(0, 1, Pos::new(x * TILE + TILE / 3, y * TILE + TILE / 3));
                let home = w.unit(id).unwrap().pos;
                for (to, down) in [(MIDDLE, false), (home, true)] {
                    w.order_move(&[id], to);
                    let (mut seen, mut last, mut airborne) = (Vec::new(), None, 0);
                    let leap = *form.leaps.of(&Crossing { face, down, tile: (0, 0) });
                    for _ in 0..24 * 12 {
                        w.step();
                        let u = w.unit(id).unwrap();
                        let (tx, ty) = u.pos.tile();
                        let what = format!("{} {face:?} down {down}: {:?} in {:?}", form.name, u.pos, u.jump);
                        match &u.jump {
                            None => assert!(w.layers[0].open(tx, ty), "{what}: it can stand there"),
                            Some(j) => {
                                if last.is_none_or(|l: Jump| l.ticks > j.ticks) {
                                    seen.push((j.crossing.face, j.crossing.down));
                                }
                                airborne += j.in_air() as u32;
                                if j.part().0 == Part::Crouch {
                                    assert_eq!(u.pos, j.take, "{what}: it's still while it crouches");
                                }
                            }
                        }
                        last = u.jump;
                        if !u.is_moving() && u.jump.is_none() {
                            break;
                        }
                    }
                    let u = w.unit(id).unwrap();
                    assert!(!u.is_moving() && u.pos.dist(to) < 2 * TILE as i64, "{} {face:?} down {down}: it stops at {:?} on its way to {to:?}", form.name, u.pos);
                    assert_eq!(seen, [(face, down)], "{}", form.name);
                    assert_eq!(airborne, leap.air, "{} {face:?} down {down}", form.name);
                }
            }
        }
    }

    /// A unit and its image on the other side of the map go up opposite faces and down again as
    /// each other's image, tick for tick.
    #[test]
    fn a_jump_over_a_west_face_is_one_over_an_east_face_turned_round() {
        let twin = |p: Pos| Pos::new(16 * TILE - p.x, p.y);
        for form in climbers() {
            let (mut a, mut b) = (world(form), world(form));
            let at = Pos::new(TILE + 777, 7 * TILE + 1234);
            let (i, j) = (a.spawn(0, 1, at), b.spawn(0, 1, twin(at)));
            for to in [Pos::new(8 * TILE - 99, 8 * TILE), at] {
                a.order_move(&[i], to);
                b.order_move(&[j], twin(to));
                for t in 0..24 * 8 {
                    a.step();
                    b.step();
                    let (p, q) = (a.unit(i).unwrap().pos, b.unit(j).unwrap().pos);
                    assert_eq!(twin(p), q, "{} tick {t}", form.name);
                    assert_eq!((15 - p.tile().0, p.tile().1), q.tile(), "{} tick {t}: on the same side of the line", form.name);
                }
            }
        }
    }

    /// Units standing along the foot of a cliff to shoot don't keep the ones behind them down.
    /// (Wide ones take off from a tile further back, which a row of them fills: those do, as
    /// they'd keep each other from getting by anywhere.)
    #[test]
    fn those_standing_at_the_edge_keep_nobody_from_going_over() {
        for form in climbers() {
            let mut w = world(form);
            if w.layers[0].clear > 0 {
                continue;
            }
            // A row of them all the way along the south face, each right where one takes off.
            let r = form.radius as i32 * SUB;
            let hop = *w.layers[0].hops().all().iter().find(|h| h.crossing.face == Face::South && !h.crossing.down).unwrap();
            let y = takeoff(&hop, form.leaps.of(&hop.crossing), w.layers[0].clear, Pos::tile_center(hop.from.0, hop.from.1)).y;
            let y = y.max(12 * TILE + r);
            let row: Vec<u32> = (0..12 * TILE / (2 * r)).map(|k| w.spawn(0, 1, Pos::new(2 * TILE + r + k * 2 * r, y))).collect();
            let up = w.spawn(0, 1, Pos::new(8 * TILE - 700, 15 * TILE));
            w.order_move(&[up], MIDDLE);
            for _ in 0..24 * 8 {
                w.units.iter_mut().filter(|u| row.contains(&u.id)).for_each(|u| u.rooted = true);
                w.step();
            }
            assert!(w.unit(up).unwrap().pos.dist(MIDDLE) < 2 * TILE as i64, "{}: it's still at {:?}", form.name, w.unit(up).unwrap().pos);
        }
    }

    /// Each jump goes both ways, between tiles that are open, and corners have none; a building
    /// where one lands takes it away.
    #[test]
    fn jumps_go_both_ways_and_none_over_a_corner() {
        let map = Map::parse(PLATEAU).unwrap();
        for clear in 0..3 {
            let mut layer = Layer::new(&map, WALK | CLIMB, clear);
            let hops = layer.hops().all().to_vec();
            assert!(!hops.is_empty(), "{clear}");
            for h in &hops {
                assert!(layer.open(h.from.0, h.from.1) && layer.open(h.to.0, h.to.1));
                assert!(hops.iter().any(|b| (b.from, b.to, b.crossing.down) == (h.to, h.from, !h.crossing.down) && b.cost() == h.cost()), "{h:?}");
                assert!(![(4, 11), (11, 11)].contains(&h.crossing.tile), "{h:?}");
                assert!((h.cost() as usize) < crate::terrain::RING_WITH_JUMPS);
            }
            if clear == 0 {
                // Six over each of the south and north edges, and one for every row of the sides.
                assert_eq!(hops.len(), 2 * (6 + 6 + 6 + 6));
                let mut blocked = vec![false; 16 * 17];
                blocked[12 * 16 + 7] = true;
                layer.reblock(&map, &blocked, (7, 12, 1, 1));
                assert_eq!(layer.hops().all().len(), hops.len() - 2);
                assert!(layer.hops_from(7, 10).is_empty() && !layer.hops_from(8, 10).is_empty());
            }
        }
        // A walker has none, and no way up.
        let walk = Layer::new(&map, WALK, 0);
        assert!(walk.hops().is_empty() && field_at(&walk, &flow_field(&walk, (8, 8)), 8, 14) == FAR);
        assert_ne!(walk.ground(8, 8), walk.ground(8, 14));
        let climb = Layer::new(&map, WALK | CLIMB, 0);
        assert_eq!(climb.ground(8, 8), climb.ground(8, 14));
    }

    /// Told to stop in the middle of a jump, it lands first; and if a building's gone up where
    /// it lands, it stands beside it.
    #[test]
    fn a_jump_runs_to_its_end() {
        let toad = climbers().find(|f| f.name == "toad").unwrap();
        for block in [false, true] {
            let mut w = world(toad);
            let id = w.spawn(0, 1, Pos::tile_center(8, 13));
            w.order_move(&[id], MIDDLE);
            while w.unit(id).unwrap().jump.is_none_or(|j| !j.in_air()) {
                w.step();
            }
            let land = w.unit(id).unwrap().jump.unwrap().out;
            w.order_stop(&[id]);
            if block {
                w.set_blocked(land.tile().0, land.tile().1, 1, 1, true);
            }
            for _ in 0..24 {
                w.step();
            }
            let u = w.unit(id).unwrap();
            assert!(u.jump.is_none() && !u.is_moving() && w.layers[0].open_at(u.pos));
            assert_eq!(u.pos == land, !block);
        }
    }

    /// Nobody in the air is pushed or pushes, and one crouching at the edge stands fast.
    #[test]
    fn a_crowd_crosses_one_after_another() {
        let toad = climbers().find(|f| f.name == "toad").unwrap();
        let mut w = world(toad);
        let ids: Vec<u32> = (0..12).map(|i| w.spawn(0, 1, Pos::new(7 * TILE + i % 4 * TILE / 2, 13 * TILE + i / 4 * TILE / 2))).collect();
        w.order_move(&ids, MIDDLE);
        for _ in 0..24 * 10 {
            w.step();
            for u in &w.units {
                if let Some(j) = &u.jump {
                    assert_eq!(u.pos, j.at());
                }
            }
        }
        assert!(w.units.iter().all(|u| !u.is_moving() && u.jump.is_none() && w.layers[0].ground(u.pos.tile().0, u.pos.tile().1).is_some() && (5..11).contains(&u.pos.tile().1)));
    }
}
