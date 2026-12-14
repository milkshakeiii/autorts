//! A side's own way round of looking at the map.
//!
//! Every map of the game's is its own image, mirrored or turned half way
//! round (`Map::image`), and a bot should play from one start as the image
//! of how it plays from the other. Most of what it decides can be said
//! without the compass at all: the nearest, the one nearer home, the one
//! nearer the middle of the map. A `Frame` is for what's left. Going
//! through places in some order, taking the first of several that are
//! exactly as good, rounding a place to a tile or a sum to a whole number:
//! each has to go one way or the other, and by the compass that's one thing
//! at one start and its opposite at the other.
//!
//! So each side has a frame. The side that starts to the west (or, of two in
//! one column, to the north) reads the map as it's drawn: west to east, north
//! to south, rounding down. The other reads it as its image: on a map
//! mirrored west to east it goes east to west and rounds its west-to-east
//! numbers up; on one turned half way round it does both that and the same
//! north to south. What one side does is then the image of what the other
//! does, whatever it was.
//!
//! The rules this is part of are in design/even-sides.md.

use autorts_sim::game::Game;
use autorts_sim::terrain::{Pos, TILE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// 1 where this side reads the map as drawn, -1 where it reads it the
    /// other way: west to east, and north to south.
    fx: i32,
    fy: i32,
}

impl Frame {
    /// The frame of the side whose home is at `home`, the other's at `enemy_home`.
    pub fn of(g: &Game, home: Pos, enemy_home: Pos) -> Frame {
        let (west_east, north_south) = g.world.map.image();
        let as_drawn = (home.x, home.y) <= (enemy_home.x, enemy_home.y);
        Frame { fx: if as_drawn || !west_east { 1 } else { -1 }, fy: if as_drawn || !north_south { 1 } else { -1 } }
    }

    /// The frame of the map as it's drawn.
    pub fn as_drawn() -> Frame {
        Frame { fx: 1, fy: 1 }
    }

    /// Something to put places in order by, row by row as this side reads
    /// the map: for going through places, and for choosing between two that
    /// are exactly as good by everything else.
    pub fn key(&self, p: Pos) -> (i64, i64) {
        (self.fy as i64 * p.y as i64, self.fx as i64 * p.x as i64)
    }

    /// The same for a step from one place to another, and with the rows and
    /// columns each read forwards or backwards (`turn`, 0 to 3): four ways
    /// round that are the same four for both sides.
    pub fn step_key(&self, dx: i64, dy: i64, turn: i32) -> (i64, i64) {
        let sx = if turn & 1 == 1 { -self.fx } else { self.fx } as i64;
        let sy = if turn & 2 == 2 { -self.fy } else { self.fy } as i64;
        (sy * dy, sx * dx)
    }

    /// The tile a place is in. A place exactly on the line between two tiles
    /// is in the one this side reads second.
    pub fn tile(&self, p: Pos) -> (i32, i32) {
        ((if self.fx > 0 { p.x } else { p.x - 1 }).div_euclid(TILE), (if self.fy > 0 { p.y } else { p.y - 1 }).div_euclid(TILE))
    }

    /// A place given as the map's drawn, as this side reads it: itself, or
    /// its twin on a map `w` by `h` sub-pixels.
    pub fn as_read(&self, p: Pos, w: i32, h: i32) -> Pos {
        Pos::new(if self.fx > 0 { p.x } else { w - p.x }, if self.fy > 0 { p.y } else { h - p.y })
    }

    /// The tile just past a block of tiles' first corner, as this side reads
    /// the map: below its west end as drawn (`(x, y, w, h)`).
    pub fn corner_past(&self, rect: (i32, i32, i32, i32)) -> (i32, i32) {
        (if self.fx > 0 { rect.0 } else { rect.0 + rect.2 - 1 }, if self.fy > 0 { rect.1 + rect.3 } else { rect.1 - 1 })
    }

    /// Which way this side reads the map, as steps of one: west to east,
    /// and north to south.
    pub fn signs(&self) -> (i32, i32) {
        (self.fx, self.fy)
    }

    /// One number divided by another, rounded down as this side reads the
    /// map west to east (`x`) or north to south (`y`).
    pub fn x(&self, sum: i64, n: i64) -> i64 {
        if self.fx > 0 { sum.div_euclid(n) } else { -(-sum).div_euclid(n) }
    }

    pub fn y(&self, sum: i64, n: i64) -> i64 {
        if self.fy > 0 { sum.div_euclid(n) } else { -(-sum).div_euclid(n) }
    }

    /// The middle of some places: `None` of none.
    pub fn mean(&self, places: impl Iterator<Item = Pos>) -> Option<Pos> {
        let (mut sx, mut sy, mut n) = (0i64, 0i64, 0i64);
        for p in places {
            sx += p.x as i64;
            sy += p.y as i64;
            n += 1;
        }
        (n > 0).then(|| Pos::new(self.x(sx, n) as i32, self.y(sy, n) as i32))
    }
}

/// The top-left tiles a building `w` by `h` could have in the `r`th ring
/// round a point, in the order a side goes through them: its middle `r` tiles
/// from the point, to the nearest tile, west to east or north to south,
/// whichever is more. `turn` (0 to 3) is which corner of the ring it starts
/// from, as that side reads the map.
///
/// (Bot v4's rings were round the tile east of its main building's middle,
/// begun from a corner by the compass: one side's first building went up on
/// the side of its main building toward its patches and the other's on the
/// side away from them. This is the first thing `mirror::beside_its_image`
/// found, 43 seconds into every team's match on both maps tried.)
pub fn ring(frame: &Frame, centre: Pos, w: i32, h: i32, r: i32, turn: i32) -> Vec<(i32, i32)> {
    let (cx, cy) = centre.tile();
    let mut out: Vec<((i64, i64), (i32, i32))> = Vec::new();
    for y in cy - r - h - 1..=cy + r + 1 {
        for x in cx - r - w - 1..=cx + r + 1 {
            let (dx, dy) = ((x * TILE + w * TILE / 2 - centre.x) as i64, (y * TILE + h * TILE / 2 - centre.y) as i64);
            if (dx.abs().max(dy.abs()) + TILE as i64 / 2) / TILE as i64 == r as i64 {
                out.push((frame.step_key(dx, dy, turn), (x, y)));
            }
        }
    }
    out.sort();
    out.into_iter().map(|o| o.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What one side's frame makes of a place is what the other's makes of
    /// its twin: tiles, the order of places, means and rings, on a map
    /// mirrored west to east and on one turned half way round.
    #[test]
    fn the_two_sides_frames_are_each_others_image() {
        for (west_east, north_south) in [(true, false), (true, true), (false, true)] {
            let (w, h) = (96 * TILE, 64 * TILE);
            let twin = |p: Pos| Pos::new(if west_east { w - p.x } else { p.x }, if north_south { h - p.y } else { p.y });
            let tile_twin = |t: (i32, i32), tw: i32, th: i32| (if west_east { 96 - t.0 - tw } else { t.0 }, if north_south { 64 - t.1 - th } else { t.1 });
            let (ours, theirs) = (Frame::as_drawn(), Frame { fx: if west_east { -1 } else { 1 }, fy: if north_south { -1 } else { 1 } });
            // Places on tile lines, on corners and off them.
            let places: Vec<Pos> = (0..40).map(|i| Pos::new(7 * TILE + (i % 5) * TILE / 2 + (i % 3) * 77, 9 * TILE + (i / 5) * TILE / 2 + (i % 4) * 131)).collect();
            for &p in &places {
                assert_eq!(tile_twin(ours.tile(p), 1, 1), theirs.tile(twin(p)), "the tile of {p:?}");
            }
            for &p in &places {
                for &q in &places {
                    assert_eq!(ours.key(p).cmp(&ours.key(q)), theirs.key(twin(p)).cmp(&theirs.key(twin(q))), "{p:?} and {q:?} in order");
                }
            }
            for n in 1..places.len() {
                let mean = ours.mean(places[..n].iter().copied()).unwrap();
                assert_eq!(twin(mean), theirs.mean(places[..n].iter().map(|p| twin(*p))).unwrap(), "the middle of the first {n}");
            }
            // Rings round the middle of a building four tiles by three, and
            // round a point off any line, for buildings of every size.
            for centre in [Pos::new(20 * TILE, 30 * TILE + TILE / 2), Pos::new(41 * TILE + 900, 17 * TILE + 5000)] {
                for (bw, bh) in [(1, 1), (2, 2), (3, 2), (4, 3), (3, 3)] {
                    for r in 0..7 {
                        for turn in 0..4 {
                            let here = ring(&ours, centre, bw, bh, r, turn);
                            let there = ring(&theirs, twin(centre), bw, bh, r, turn);
                            assert!(r == 0 || !here.is_empty(), "ring {r} round {centre:?}, {bw} by {bh}");
                            assert_eq!(here.iter().map(|&t| tile_twin(t, bw, bh)).collect::<Vec<_>>(), there, "ring {r} round {centre:?}, {bw} by {bh}, turn {turn}");
                        }
                    }
                }
            }
        }
    }
}
