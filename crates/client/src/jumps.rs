//! Jumps across one-tile cliffs, as the sprite test's mocks worked them out and Henry
//! passed them (`design/sprite-sheets.md`, sections 4 and 5).
//!
//! - **Timing**, from the jump's own frames: the frames whose feet lift at least a
//!   quarter of the highest lift (and 2 px) are in the air. Before them, the crouch
//!   frames play with the unit still; the first frame, a standing pose, is skipped.
//!   Each crouch, air and first landing frame shows for 0.1 s (the mocks' 2 ticks at 20
//!   a second), and any later landing frames 0.05 s. A unit may hold its air frames
//!   longer, so a taller arc hangs in the air (the Megabeast's, at 5 a second).
//! - **The path**: the unit moves only in the air. Over the ground it goes at an even
//!   speed, and up or down it eases like a real jump (fast then slowing going up, slow
//!   then falling going down). It carries half its walking speed through the air. A unit
//!   with an apex arcs that far above the cliff's top (`arc`). Henry, of the Megabeast's:
//!   "can you add more 'up' to the arc? aka make it a taller arc?"
//! - **Takeoff and landing**, by the feet: see `plan`.
//!
//! In a match the rules make the jump (`autorts_sim::jump`), by what each sprite's frames say
//! here: `table` writes `art/jumps.toml`, and `frame` and `place` show a unit in the middle of
//! one. The movement demo, which came first and tries sprites out before they're in a team,
//! plans routes with jumps itself and moves the unit while it jumps.
//!
//! **In a match, sprites with no jump of their own.** The beetles and the walking robot take
//! off, cross and land on their flying form's own frames (Henry, of the beetle: "we can use
//! take-off then land for jumping"), a frame a tick, so that it takes about a second (*Claude's
//! pick*). One with neither, like the buggy, which only the army builder can have climbing,
//! goes over in a plain hop as it stands.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub use autorts_sim::jump::{Crossing, Face};
use autorts_sim::jump::{Jump, Leap, Leaps, Part};
use autorts_sim::map::{Map, TILE_PX, Tile};
use autorts_sim::terrain::{Layer, NEIGHBOURS, SUB, step_ok};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::sprites::{Frame, SpriteSet, UnitSprites};

/// Seconds a crouch, air or first landing frame shows.
const FRAME_S: f32 = 0.1;
/// Seconds each later landing frame shows.
const LATER_S: f32 = 0.05;
/// The share of its walking speed a unit carries through the air.
pub const CARRY: f32 = 0.5;
/// Going down off a north-facing edge, the front foot stops this far onto the rim's rock.
const RIM: f32 = 3.0;
/// How far, in pixels, a sprite keeps out of the rock beyond what its frames need: a
/// sprite is drawn at a whole pixel, which can move it half a pixel closer.
const CLEAR: f32 = 1.0;
const C: f32 = TILE_PX as f32;
const TICK_S: f32 = 1.0 / TICKS_PER_SECOND as f32;

/// When a jump's frames show, and when it's in the air.
#[derive(Clone, Debug)]
pub struct Timing {
    /// Each frame shown: its index, and when it starts and ends, in seconds.
    shown: Vec<(usize, f32, f32)>,
    /// When the unit leaves the ground, and how long it's in the air, in seconds.
    pub air_start: f32,
    pub air_len: f32,
    pub total: f32,
    /// The first and last air frames.
    pub a0: usize,
    pub a1: usize,
}

impl Timing {
    pub fn new(jump: &[Frame]) -> Timing {
        Timing::with_air(jump, 0.0)
    }

    /// With its air frames shown `air_fps` a second; 0 for the usual 10.
    pub fn with_air(jump: &[Frame], air_fps: f32) -> Timing {
        let air_s = if air_fps > 0.0 { 1.0 / air_fps } else { FRAME_S };
        let n = jump.len();
        // How far each frame's feet are off the ground.
        let lift: Vec<f32> = jump.iter().map(|f| -(f.feet.yl + f.feet.yr) / 2.0).collect();
        let top = lift.iter().copied().fold(0.0, f32::max);
        let thr = (0.25 * top).round().max(2.0);
        let air: Vec<usize> = (0..n).filter(|&i| lift[i] >= thr).collect();
        let (a0, a1) = match (air.first(), air.last()) {
            (Some(&a), Some(&b)) => (a.max(1), b.max(1)),
            _ => (n / 2, n / 2),
        };
        let mut plan: Vec<(usize, f32)> = (1..a0).map(|i| (i, FRAME_S)).collect();
        let air_start = plan.len() as f32 * FRAME_S;
        plan.extend((a0..=a1).map(|i| (i, air_s)));
        let air_len = (a1 - a0 + 1) as f32 * air_s;
        plan.push(((a1 + 1).min(n - 1), FRAME_S));
        plan.extend((a1 + 2..n).map(|i| (i, LATER_S)));
        let mut shown = Vec::new();
        let mut t = 0.0;
        for (i, d) in plan {
            shown.push((i, t, t + d));
            t += d;
        }
        Timing { shown, air_start, air_len, total: t, a0, a1 }
    }

    /// The frame showing `t` seconds into the jump.
    pub fn frame_at(&self, t: f32) -> usize {
        self.shown.iter().find(|&&(_, _, end)| t < end).unwrap_or(self.shown.last().unwrap()).0
    }

    /// How much of the air phase is done at the tick showing `t` seconds into the jump.
    /// The first tick in the air already moves, as in the mocks.
    pub fn air_share(&self, t: f32) -> f32 {
        if t < self.air_start { 0.0 } else { ((t - self.air_start + TICK_S) / self.air_len).clamp(0.0, 1.0) }
    }
}

fn tile_at(map: &Map, x: i32, y: i32) -> Option<Tile> {
    (x >= 0 && y >= 0 && (x as usize) < map.width() && (y as usize) < map.height()).then(|| map.tile(x as usize, y as usize))
}

fn high(t: Option<Tile>) -> bool {
    t == Some(Tile::High)
}

fn low(t: Option<Tile>) -> bool {
    matches!(t, Some(Tile::Low | Tile::Ramp | Tile::Base))
}

/// Which way a cliff tile faces. None for a corner, where the cliff turns, and for
/// anything else that isn't one clean face.
pub fn face(map: &Map, x: i32, y: i32) -> Option<Face> {
    if tile_at(map, x, y) != Some(Tile::Cliff) {
        return None;
    }
    let at = |dx: i32, dy: i32| tile_at(map, x + dx, y + dy);
    if high(at(0, -1)) && low(at(0, 1)) {
        Some(Face::South)
    } else if high(at(0, 1)) && low(at(0, -1)) {
        Some(Face::North)
    } else if high(at(-1, 0)) && low(at(1, 0)) {
        Some(Face::East)
    } else if high(at(1, 0)) && low(at(-1, 0)) {
        Some(Face::West)
    } else {
        None
    }
}

/// Whether a point of a unit's sprite, drawn `h` px above its feet at world x `x`, is
/// inside a cliff, for a unit on the ground below one. Henry, 2026-12-05: "there's a bug
/// where the Dino's nose clips through the terrain sometimes."
///
/// - Beside a face looking east or west a sprite is seen side on, so the point is as far
///   back as the feet. The face slopes across its tile, from the cliff's height on the
///   plateau's side to nothing on the low ground's, and the plateau is solid below its
///   height. (That's the demo's face. A match's is a straight wall at the low side, which
///   `plan` keeps clear of too.)
/// - In the shadow under a north-facing edge, the plateau stands in front: a point drawn
///   below the edge is behind it.
///
/// Facing the south rock face, a sprite is seen from in front or behind, where how far
/// back a point is and how high it is can't be told apart, so nothing there counts.
///
/// Beside a ramp, the plateau's top is level with the ramp's, so a point over it is in
/// the rock only if it's more than `touch` px in. (The rigged Megabeast, wider than the
/// template walk's, puts a middle foot 1 to 2 px over the plateau beside the ramp
/// walking up it off centre.)
///
/// `touch` is how far, in pixels, it may touch the rock and not count.
pub fn in_rock(map: &Map, feet: (f32, f32), x: f32, h: f32, touch: f32) -> bool {
    let (fx, fy) = ((feet.0 / C).floor() as i32, (feet.1 / C).floor() as i32);
    let tx = (x / C).floor() as i32;
    if face(map, fx, fy) == Some(Face::North) {
        return feet.1 - h - touch >= (fy + 1) as f32 * C && matches!(tile_at(map, tx, fy + 1), Some(Tile::High | Tile::Cliff));
    }
    if h + touch >= C || !low(tile_at(map, fx, fy)) {
        return false;
    }
    // A foot drawn a pixel below the ground point is still on the ground.
    let allowed = h.max(0.0) + touch;
    match (tile_at(map, tx, fy), face(map, tx, fy)) {
        (Some(Tile::High), _) => (if tx > fx { x - tx as f32 * C } else { (tx + 1) as f32 * C - x }) > touch,
        (_, Some(Face::East)) => (tx + 1) as f32 * C - x > allowed,
        (_, Some(Face::West)) => x - tx as f32 * C > allowed,
        _ => false,
    }
}

/// The tile a jump takes off from and the one it lands on, on a map where a cliff facing north
/// is a row of cliff tiles too, the shadow at the plateau's foot, as the movement demo's is
/// (a match's isn't: `autorts_sim::jump`). The height is an illusion: a cliff is drawn a tile
/// tall, so a jump down an east or west face also moves a tile south, and one up it a tile
/// north.
fn ends(c: &Crossing) -> ((i32, i32), (i32, i32)) {
    let (x, y) = c.tile;
    let (dx, dy) = c.dir();
    match (c.vertical(), c.down) {
        (true, _) => ((x - dx, y - dy), (x + dx, y + dy)),
        (false, true) => ((x - dx, y), (x + dx, y + 1)),
        (false, false) => ((x - dx, y + 1), (x + dx, y)),
    }
}

/// Whether the ground fits a jump: east or west, the low ground a row south of the cliff
/// tile, and the face continuing down beside it.
fn fits(c: &Crossing, map: &Map) -> bool {
    if c.vertical() {
        return true;
    }
    let (x, y) = c.tile;
    let low_dx = if c.face == Face::East { 1 } else { -1 };
    low(tile_at(map, x + low_dx, y + 1)) && tile_at(map, x, y + 1) == Some(Tile::Cliff)
}

/// A jump's path: the ground point at takeoff, a part moved evenly with the air phase,
/// and a part eased like a jump. `at(1.0)` is where it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JumpPath {
    pub take: (f32, f32),
    pub ground: (f32, f32),
    pub height: (f32, f32),
    pub up: bool,
    pub facing: usize,
    /// How far above the cliff's top the arc peaks, in pixels (`arc`).
    pub apex: f32,
}

impl JumpPath {
    pub fn at(&self, s: f32) -> (f32, f32) {
        let end = if self.up { 1.0 } else { -1.0 };
        let h = arc(end, self.apex / self.height.0.hypot(self.height.1), s) * end;
        (self.take.0 + self.ground.0 * s + self.height.0 * h, self.take.1 + self.ground.1 * s + self.height.1 * h)
    }

    pub fn land(&self) -> (f32, f32) {
        self.at(1.0)
    }
}

/// How high a jump is, `s` of the way through the air, in cliff heights: a fall under
/// steady gravity from 0 to `end` (1 going up, -1 going down), peaking `apex` cliff heights
/// above the higher end. With no apex, going up it slows to a stop at the top, `1 − (1 − s)²`,
/// and going down it falls from a standstill, `−s²`.
pub fn arc(end: f32, apex: f32, s: f32) -> f32 {
    let top = end.max(0.0) + apex.max(0.0);
    // a s² + b s, through `end` at 1, its highest point `top`.
    let a = (end - 2.0 * top) - 2.0 * (top * (top - end)).sqrt();
    a * s * s + (end - a) * s
}

fn lowest(fs: &[&Frame], f: impl Fn(&Frame) -> f32) -> f32 {
    fs.iter().map(|&x| f(x)).fold(f32::INFINITY, f32::min)
}

fn highest(fs: &[&Frame], f: impl Fn(&Frame) -> f32) -> f32 {
    fs.iter().map(|&x| f(x)).fold(f32::NEG_INFINITY, f32::max)
}

/// Where a jump takes off and lands, in world pixels. `lateral` is the unit's x for a
/// jump north or south, and its y at takeoff for one east or west.
///
/// - Facing south (the rock face), the ground point normally touches the top edge.
///   With ledge clearance, the full grounded outline stays on the plateau. The
///   extra distance at the bottom keeps a long body clear of the wall.
/// - A long body facing north or south shows its lowest pixels at one end only, so its
///   sprite says how far its other feet are (`far_feet`). They're the ones that stop short
///   of the wall or on the rim going up or down, or land clear behind it, as a side-on one's
///   do; and its grounded outline stays on the plateau.
/// - East or west: the front foot is at the edge as it takes off (going up, the
///   carried distance short of it), and the back foot lands clear of the cliff column
///   (going down, the carried distance past it). Side clearance adds space at the low
///   end and keeps the tail clear while the unit settles. With rim clearance, the
///   plateau extends across the cliff tile and the entire carried load clears the wall.
/// - Facing north: going down, the front foot stops on the rim's rock, in no crouch or
///   walk frame past it, and it lands with its back foot the carried distance past the
///   edge, in the shadow. Going up, the front foot reaches the edge, no further, and it
///   lands the carried distance onto the plateau.
///
/// On the low ground, where it walks up and crouches or lands and walks away, no part of
/// it below the cliff's height reaches into the rock (`in_rock`), or over the rim of a
/// match's straight side cliff: a long head or tail moves the takeoff or landing back
/// from the cliff. `outline` gives a frame's opaque
/// pixels, each as its x from the ground point and its height above it.
pub fn plan(
    c: &Crossing, lateral: f32, sprite: &UnitSprites, timing: &Timing, outline: &dyn Fn(&Frame) -> Vec<(f32, f32)>,
) -> JumpPath {
    let facing = c.facing();
    let (jump, walk) = (&sprite.jump[facing], &sprite.walk[facing]);
    let speed = sprite.speed;
    let (x, y) = (c.tile.0 as f32 * C, c.tile.1 as f32 * C);
    let n = jump.len();
    let d = CARRY * speed * timing.air_len;
    let v = speed * TICK_S;
    let crouch: Vec<&Frame> = if timing.a0 > 1 { jump[1..timing.a0].iter().collect() } else { vec![&jump[0]] };
    let landing = &jump[(timing.a1 + 1).min(n - 1)];
    let lands: Vec<&Frame> = jump[(timing.a1 + 1).min(n - 1)..].iter().collect();
    let walk: Vec<&Frame> = walk.iter().collect();
    let points = |fs: &[&Frame]| fs.iter().flat_map(|&f| outline(f)).collect::<Vec<_>>();
    // How far frames reach along x (`sgn`), below the cliff's height: a match's side cliffs
    // drop straight from the rim to the low ground (`map_art`).
    let reach = |fs: &[&Frame], sgn: f32| points(fs).into_iter().filter(|&(_, h)| h < C).map(|(dx, _)| sgn * dx + CLEAR).fold(0.0, f32::max);
    // The same past their height, on the demo's side cliffs, which slope one tile across for
    // their height. `side_clearance` is space added to this one.
    let slope = |fs: &[&Frame], sgn: f32| points(fs).into_iter().filter(|&(_, h)| h < C).map(|(dx, h)| sgn * dx - h.max(0.0) + CLEAR).fold(0.0, f32::max);
    // How far below the ground point frames draw.
    let drop = |fs: &[&Frame]| points(fs).into_iter().map(|(_, h)| CLEAR - h).fold(f32::NEG_INFINITY, f32::max);
    fn both<'a>(a: &[&'a Frame], b: &[&'a Frame]) -> Vec<&'a Frame> {
        a.iter().chain(b).copied().collect()
    }
    let far_feet = f32::from(sprite.far_feet.unwrap_or(0));
    let (take, ground, height) = match c.face {
        Face::South => {
            let (mut top, mut carry) = (y, d);
            if let Some(clearance) = sprite.ledge_clearance.or(sprite.far_feet.map(|_| 0)) {
                // The planted poses and any adjacent walk phase must clear the visible rim.
                let planted = if c.down { &crouch } else { &lands };
                let extent = planted.iter().chain(&walk)
                    .map(|f| f.feet.yl.max(f.feet.yr)).fold(0.0, f32::max);
                top -= extent + (crate::shadows::RISE - TILE_PX) as f32;
                carry += f32::from(clearance).max(far_feet);
            }
            if !c.down {
                if let Some(gap) = sprite.rim_clearance {
                    carry = carry.max(d + f32::from(gap));
                }
            }
            // Only change travel over the ground. Height and shadow still follow the same arc.
            let travel = (y - top) + carry;
            if c.down { ((lateral, top), (0.0, travel), (0.0, C)) }
            else { ((lateral, y + C + carry), (0.0, -travel), (0.0, -C)) }
        }
        Face::North => {
            // The plateau's edge: the cliff tile's south side.
            let yb = y + C;
            if c.down {
                let foot = |f: &Frame| if sprite.far_feet.is_some() { -far_feet } else { f.feet.yl.min(f.feet.yr) };
                let (front, walk_front) = (lowest(&crouch, foot), lowest(&walk, foot));
                let take = (yb + RIM - front).max(yb + RIM - v - walk_front);
                // In the shadow, nothing may show below the edge: it would be behind the plateau.
                let land = (yb - d - landing.feet.yl.max(landing.feet.yr)).min(yb - drop(&both(&lands, &walk)));
                ((lateral, take), (0.0, -(C + (take - land).abs())), (0.0, C))
            } else {
                let front = highest(&crouch, |f| f.feet.yl.max(f.feet.yr));
                let walk_front = highest(&walk, |f| f.feet.yl.max(f.feet.yr));
                let take = (yb - front).min(yb + v - walk_front).min(yb - drop(&both(&crouch, &walk)));
                let back = if sprite.far_feet.is_some() { -far_feet } else { landing.feet.yl.min(landing.feet.yr) };
                let land = yb + d - back;
                ((lateral, take), (0.0, C + (land - take).abs()), (0.0, -C))
            }
        }
        Face::East | Face::West => {
            let sgn = c.dir().0 as f32;
            let (near, far) = if sgn > 0.0 { (x, x + C) } else { (x + C, x) };
            let (front, back) = if sgn > 0.0 {
                (jump[0].feet.x1, lowest(&lands, |f| f.feet.x0))
            } else {
                (jump[0].feet.x0, highest(&lands, |f| f.feet.x1))
            };
            let space = sprite.side_clearance.map_or(0., f32::from);
            // On a drawn side cliff the plateau extends to the low side of the tile.
            // Keep every planted foot on it, including the walk pose one tick away.
            let rim = sprite.rim_clearance.map(|_| {
                let inward = if c.down { -sgn } else { sgn };
                let lip = if c.down { far } else { near };
                let planted = if c.down { &crouch } else { &lands };
                let foot = |f: &Frame| if inward > 0. { -f.feet.x0 } else { f.feet.x1 };
                lip + inward * highest(planted, foot).max(highest(&walk, foot) - v)
            });
            let (tx, lx) = if c.down {
                // Landing, the tail is toward the cliff; it lands at least far enough out.
                let behind = both(&lands, &walk);
                let mut out = ((d - sgn * back).max(slope(&behind, -sgn)) + space).max(reach(&behind, -sgn));
                if sprite.side_clearance.is_some() {
                    // Even the raised tail tip should finish in front of the wall.
                    let tail = lands.iter().flat_map(|f| outline(f))
                        .map(|(dx, _)| -sgn * dx).fold(0., f32::max);
                    out = out.max(tail + RIM);
                }
                (rim.unwrap_or(near - front), far + sgn * out)
            } else {
                // Walking up and crouching, the head is toward the cliff.
                let approach = both(&crouch, &walk);
                let mut back_off = ((d + sgn * front).max(slope(&approach, sgn)) + space).max(reach(&approach, sgn));
                if let Some(gap) = sprite.rim_clearance {
                    // A floating tool can reach farther than the feet even above the sloping face.
                    let extent = highest(&approach, |f| if sgn > 0. { f.w as f32 - f.ax } else { f.ax + 1. });
                    back_off = back_off.max(extent + f32::from(gap));
                }
                (near - sgn * back_off, rim.unwrap_or(far - back))
            };
            ((tx, lateral), (lx - tx, 0.0), (0.0, if c.down { C } else { -C }))
        }
    };
    JumpPath { take, ground, height, up: !c.down, facing, apex: sprite.apex }
}

/// Where a flier lands from a crossing east or west, its x: far enough past the cliff tile
/// that `stand`, its standing picture in the crossing's facing, draws clear of it, and
/// never nearer than the middle of the tile past it. Up, nothing of it hangs back over the
/// face: Henry, of the 2x2 beetle landing a tile onto the plateau with its back half over
/// the face, "the west-facing jump lands too early". Down, nothing of it lower than the cliff
/// reaches back over the wall, as with a jumper's landing (`plan`).
pub fn flier_lands_x(c: &Crossing, stand: &Frame, outline: &dyn Fn(&Frame) -> Vec<(f32, f32)>) -> f32 {
    let sgn = c.dir().0 as f32;
    let far = c.tile.0 as f32 * C + if sgn > 0.0 { C } else { 0.0 };
    let points = outline(stand);
    let back = if c.down {
        points.iter().filter(|&&(_, h)| h < C).map(|&(dx, _)| -sgn * dx + CLEAR).fold(0.0, f32::max)
    } else {
        points.iter().map(|&(dx, _)| -sgn * dx + CLEAR).fold(0.0, f32::max)
    };
    far + sgn * back.max(C / 2.0)
}

/// How a sprite shows a jump in a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    /// Its own jump.
    Drawn,
    /// Its flying form's take-off (its landing, backwards), wing beats and landing.
    Wings,
    /// As it stands.
    Plain,
}

/// The frames of a landing nearest the air, which show with the unit on its way over, and how
/// long it beats its wings between take-off and landing, in ticks.
const ALOFT: usize = 3;
const BEATS: usize = 6;
/// A plain hop: how long it crouches, is in the air and lands, in ticks, how far from the edge
/// of a cliff that faces north or south it takes off and lands, and how high it goes over the
/// top.
const PLAIN: (u32, u32, u32) = (2, 9, 3);
const PLAIN_EDGE: f32 = 6.0;
const PLAIN_APEX: f32 = 6.0;

fn style(sprite: &UnitSprites) -> Style {
    if sprite.jump.iter().all(|j| !j.is_empty()) {
        Style::Drawn
    } else if sprite.land.iter().all(|l| l.len() > 2 * ALOFT) {
        Style::Wings
    } else {
        Style::Plain
    }
}

/// How a sprite makes a jump, as the rules have it (`Leap`): from its frames.
pub fn leap(c: &Crossing, sprite: &UnitSprites, outline: &dyn Fn(&Frame) -> Vec<(f32, f32)>) -> Leap {
    let i = c.facing();
    let sgn = (c.dir().0 + c.dir().1) as f32;
    let ticks = |s: f32| (s * TICKS_PER_SECOND as f32).round() as u32;
    let style = style(sprite);
    if style == Style::Drawn {
        let t = Timing::with_air(&sprite.jump[i], sprite.air_fps);
        let p = plan(c, 0.0, sprite, &t, outline);
        let along = |p: (f32, f32)| sgn * if c.vertical() { p.1 } else { p.0 };
        let start = if c.vertical() { c.tile.1 } else { c.tile.0 } as f32 * C;
        let (near, far) = if c.face == Face::North { (start + C, start + C) } else if sgn > 0.0 { (start, start + C) } else { (start + C, start) };
        return Leap {
            take: (sgn * near - along(p.take)).round() as i32,
            land: (along(p.land()) - sgn * far).round() as i32,
            crouch: ticks(t.air_start),
            air: ticks(t.air_len).max(1),
            settle: ticks(t.total - t.air_start - t.air_len),
        };
    }
    // It takes off and lands clear of the cliff as it stands.
    let stand = &sprite.stand[i];
    let ahead = outline(stand).iter().map(|&(dx, _)| sgn * dx + CLEAR).fold(0.0, f32::max);
    let past = |c: &Crossing| sgn * (flier_lands_x(c, stand, outline) - c.tile.0 as f32 * C - if sgn > 0.0 { C } else { 0.0 });
    let (take, land) = match (c.vertical(), style) {
        (true, Style::Wings) => (C / 2.0, C / 2.0),
        // (A long one's far feet are ahead of it going north and behind it going south.)
        (true, _) => {
            let far = f32::from(sprite.far_feet.unwrap_or(0));
            if sgn < 0.0 { (PLAIN_EDGE + far, PLAIN_EDGE) } else { (PLAIN_EDGE, PLAIN_EDGE + far) }
        }
        (false, _) => (ahead.max(C / 2.0), past(c)),
    };
    let (crouch, air, settle) = match style {
        Style::Wings => {
            let strip = (sprite.land[i].len() - ALOFT) as u32;
            (strip, (2 * ALOFT + BEATS) as u32, strip)
        }
        _ => PLAIN,
    };
    Leap { take: take.round() as i32, land: land.round() as i32, crouch, air, settle }
}

/// `art/jumps.toml`: how each ground sprite makes each jump. `cargo run -p autorts-client
/// --example jump_table` writes it.
pub fn table(set: &SpriteSet) -> String {
    let mut out = String::from(
        "# How each ground sprite jumps a cliff, for the rules (crates/sim/src/jump.rs), worked out\n\
         # from its frames (crates/client/src/jumps.rs). Don't edit it: after a sprite's jump,\n\
         # landing, walk or standing pictures change, or a new one comes in, write it again with\n\
         #   cargo run -p autorts-client --example jump_table\n\
         #\n\
         # Down and up a cliff that faces each way (west is east, turned round): how many pixels\n\
         # short of the cliff it takes off and how many past it lands, and how many ticks it\n\
         # crouches, is in the air and takes to land.\n",
    );
    for u in set.units.iter().filter(|u| u.walks() && !TEST_UNITS.contains(&u.name.as_str())) {
        out += &format!("\n[{}]\n", u.name);
        for (k, name) in Leaps::NAMES.iter().enumerate() {
            let face = [Face::South, Face::East, Face::North][k / 2];
            let l = leap(&Crossing { face, down: k % 2 == 0, tile: (5, 5) }, u, &|f| set.outline(f));
            out += &format!("{name} = [{}, {}, {}, {}, {}]\n", l.take, l.land, l.crouch, l.air, l.settle);
        }
    }
    out
}

/// The movement demo's first two, which no team can have.
const TEST_UNITS: [&str; 2] = ["scout", "dinosaur"];

/// The picture of a unit in the middle of a jump, for as long as it isn't walking (None: on its
/// way to where it takes off, or on from where it landed), and whether that's one of its flying
/// form's: on the wing, or coming off the ground or down.
pub(crate) fn frame<'a>(sprite: &'a UnitSprites, j: &Jump) -> Option<(&'a Frame, Option<Wing>)> {
    let i = j.crossing.facing();
    let (part, k, n) = j.part();
    if matches!(part, Part::Approach | Part::Out) {
        return None;
    }
    let share = (k.max(1) as f32 - 0.5) / n as f32;
    Some(match style(sprite) {
        Style::Drawn => {
            let t = Timing::with_air(&sprite.jump[i], sprite.air_fps);
            let land = t.air_start + t.air_len;
            let at = match part {
                Part::Crouch => share * t.air_start,
                Part::Air => t.air_start + share * t.air_len,
                _ => land + share * (t.total - land),
            };
            (&sprite.jump[i][t.frame_at(at)], None)
        }
        Style::Wings => {
            let (land, k) = (&sprite.land[i], k.max(1) as usize);
            let strip = |f: usize| (&land[f.min(land.len() - 1)], Some(Wing::Strip));
            match part {
                Part::Crouch => strip(land.len() - k),
                Part::Air if k <= ALOFT => strip(ALOFT - k),
                Part::Air if k > ALOFT + BEATS => strip(k - ALOFT - BEATS - 1),
                Part::Air => (&sprite.fly[i][(k - ALOFT - 1) / 2 % sprite.fly[i].len()], Some(Wing::Beat)),
                _ => strip(ALOFT + k - 1),
            }
        }
        Style::Plain => (&sprite.stand[i], None),
    })
}

/// Which of its flying form's pictures a jumper shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wing {
    /// Off the ground, or down onto it.
    Strip,
    Beat,
}

/// Where a unit in the middle of a jump is drawn, in world pixels, and how high it is over the
/// low ground, in cliff heights.
pub fn place(sprite: &UnitSprites, j: &Jump) -> ((f32, f32), f32) {
    let px = |p: autorts_sim::terrain::Pos| (p.x as f32 / SUB as f32, p.y as f32 / SUB as f32);
    let up = !j.crossing.down;
    let (part, k, n) = j.part();
    let s = match part {
        Part::Approach | Part::Crouch => 0.0,
        Part::Air => k as f32 / n as f32,
        Part::Settle | Part::Out => 1.0,
    };
    let apex = if style(sprite) == Style::Plain { PLAIN_APEX } else { sprite.apex };
    let high = |s: f32| {
        let z = arc(if up { 1.0 } else { -1.0 }, apex / C, s);
        if up { z } else { 1.0 + z }
    };
    if part != Part::Air {
        return (px(j.at()), high(s));
    }
    let (take, land) = (px(j.take), px(j.land));
    let height = if up { -C } else { C };
    let path = JumpPath {
        take, ground: (land.0 - take.0, land.1 - take.1 - height), height: (0.0, height), up, facing: j.crossing.facing(), apex,
    };
    (path.at(s), high(s))
}

/// A jump a unit can make: the crossing, and the open tiles it walks from and on to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hop {
    pub crossing: Crossing,
    pub from: (i32, i32),
    pub to: (i32, i32),
}

/// Every jump that units on a layer can make. A wide unit can't stand next to a cliff,
/// so it walks from a tile further back and on to one further on.
pub fn hops(map: &Map, layer: &Layer) -> Vec<Hop> {
    let mut out = Vec::new();
    for y in 0..map.height() as i32 {
        for x in 0..map.width() as i32 {
            let Some(face) = face(map, x, y) else { continue };
            for down in [true, false] {
                let crossing = Crossing { face, down, tile: (x, y) };
                if !fits(&crossing, map) {
                    continue;
                }
                let ((ax, ay), (bx, by)) = ends(&crossing);
                let (dx, dy) = crossing.dir();
                let from = [(ax, ay), (ax - dx, ay - dy)].into_iter().find(|&(x, y)| layer.open(x, y));
                let to = [(bx, by), (bx + dx, by + dy)].into_iter().find(|&(x, y)| layer.open(x, y));
                if let (Some(from), Some(to)) = (from, to) {
                    out.push(Hop { crossing, from, to });
                }
            }
        }
    }
    out
}

/// The cheapest way from one tile to another, walking and jumping: the jumps to make on
/// the way, in order (none if it walks). If the goal can't be reached, the way to the
/// reachable tile nearest it. A jump costs its distance plus a tile, so a unit walks
/// when that's about as short; `seed` adds a little to each jump's cost, different for
/// each unit, so a group spreads along a cliff.
pub fn route(layer: &Layer, hops: &[Hop], start: (i32, i32), goal: (i32, i32), seed: u32) -> Vec<Hop> {
    let (w, h) = (layer.w, layer.h);
    let idx = |(x, y): (i32, i32)| (y * w + x) as usize;
    let mut from_here: Vec<Vec<usize>> = vec![Vec::new(); (w * h) as usize];
    for (k, hop) in hops.iter().enumerate() {
        from_here[idx(hop.from)].push(k);
    }
    let mut dist = vec![u32::MAX; (w * h) as usize];
    // How each tile was reached: the tile before, and the jump if it was one.
    type Came = ((i32, i32), Option<usize>);
    let mut prev: Vec<Option<Came>> = vec![None; (w * h) as usize];
    let mut heap = BinaryHeap::new();
    if !layer.open(start.0, start.1) {
        return Vec::new();
    }
    dist[idx(start)] = 0;
    heap.push(Reverse((0u32, start.1, start.0)));
    while let Some(Reverse((d, y, x))) = heap.pop() {
        if d > dist[idx((x, y))] {
            continue;
        }
        if (x, y) == goal {
            break;
        }
        let mut relax = |to: (i32, i32), cost: u32, hop: Option<usize>, heap: &mut BinaryHeap<Reverse<(u32, i32, i32)>>| {
            let nd = d + cost;
            if nd < dist[idx(to)] {
                dist[idx(to)] = nd;
                prev[idx(to)] = Some(((x, y), hop));
                heap.push(Reverse((nd, to.1, to.0)));
            }
        };
        for &(dx, dy, c) in &NEIGHBOURS {
            if step_ok(layer, x, y, dx, dy) {
                relax((x + dx, y + dy), c, None, &mut heap);
            }
        }
        for &k in &from_here[idx((x, y))] {
            let hop = &hops[k];
            let (dx, dy) = (hop.to.0 - hop.from.0, hop.to.1 - hop.from.1);
            let len = (((dx * dx + dy * dy) * 100) as f32).sqrt() as u32;
            let jitter = (seed.wrapping_mul(2_654_435_761) ^ (k as u32).wrapping_mul(40_503)).rotate_left(7) % 7;
            relax(hop.to, len + 10 + jitter, Some(k), &mut heap);
        }
    }
    // The goal, or the reached tile nearest it.
    let end = if dist[idx(goal)] != u32::MAX {
        goal
    } else {
        let mut best = start;
        let mut best_d = i64::MAX;
        for y in 0..h {
            for x in 0..w {
                if dist[idx((x, y))] != u32::MAX {
                    let dd = ((x - goal.0) as i64).pow(2) + ((y - goal.1) as i64).pow(2);
                    if dd < best_d {
                        (best, best_d) = ((x, y), dd);
                    }
                }
            }
        }
        best
    };
    let mut jumps = Vec::new();
    let mut at = end;
    while let Some((before, hop)) = prev[idx(at)] {
        if let Some(k) = hop {
            jumps.push(hops[k]);
        }
        at = before;
    }
    jumps.reverse();
    jumps
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rules jump by numbers worked out from the frames: they have to be these frames'.
    #[test]
    fn the_rules_jump_as_the_frames_are_drawn() {
        let file = include_str!("../../../art/jumps.toml").replace("\r\n", "\n");
        assert!(file == table(SpriteSet::shared()), "write it again: cargo run -p autorts-client --release --example jump_table");
    }

    #[test]
    fn the_scouts_jump_takes_about_two_thirds_of_a_second() {
        let s = SpriteSet::test_units();
        let t = Timing::new(&s.units[0].jump[0]);
        // Facing south: frames 3 to 5 are in the air, 1 and 2 crouch.
        assert_eq!((t.a0, t.a1), (3, 5));
        assert!((t.air_start - 0.2).abs() < 1e-5 && (t.air_len - 0.3).abs() < 1e-5);
        assert!((t.total - 0.65).abs() < 1e-5, "{}", t.total);
        assert_eq!(t.frame_at(0.0), 1, "frame 0, a standing pose, is skipped");
        assert_eq!(t.frame_at(0.25), 3);
        assert_eq!(t.frame_at(0.62), 7);
        assert_eq!(t.air_share(0.1), 0.0);
        assert!((t.air_share(0.2 + 0.3 - TICK_S) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_salamander_jumps_on_the_same_frames_in_every_direction() {
        let s = SpriteSet::test_units();
        let salamander = s.units.iter().find(|u| u.name == "salamander").unwrap();
        // Facing north, the tail hangs below the feet and counts toward the measured lift.
        for (i, jump) in salamander.jump.iter().enumerate() {
            let t = Timing::new(jump);
            assert_eq!((t.a0, t.a1), (3, 5), "facing {i}");
        }
    }

    #[test]
    fn cube_worker_keeps_the_cube_clear_and_plants_its_feet_at_the_visible_rim() {
        let set = SpriteSet::shared();
        let u = set.units.iter().find(|u| u.name == "cube_worker").unwrap();
        for face in [Face::East, Face::West, Face::South] {
            for down in [true, false] {
                let c = Crossing { face, down, tile: (5, 5) };
                let d = c.facing();
                let jump = &u.jump[d];
                let timing = Timing::with_air(jump, u.air_fps);
                assert_eq!((timing.a0, timing.a1), (2, 5));
                let p = plan(&c, 176., u, &timing, &|f| set.outline(f));
                let (top, base) = if down { (p.take, p.land()) } else { (p.land(), p.take) };
                if face == Face::South {
                    assert_eq!(top.1, 5. * C - 5.);
                    let clearance = if down { 3. } else { 4. };
                    let expected = 6. * C + CARRY * u.speed * timing.air_len + clearance;
                    assert!((base.1 - expected).abs() < 0.001);
                    continue;
                }
                let (lip, inward) = if face == Face::West { (5. * C, 1.) } else { (6. * C, -1.) };
                assert_eq!((top.0 - lip) * inward, if down { 7. } else { 9. });
                if !down {
                    assert_eq!((lip - base.0) * inward, 29.);
                    for f in u.walk[d].iter().chain(&jump[..timing.a0]) {
                        for (x, _) in set.outline(f) {
                            assert!((lip - base.0 - x) * inward >= 4.);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_caecilian_clears_the_rim_in_both_directions() {
        let set = SpriteSet::shared();
        let unit = set.units.iter().find(|u| u.name == "caecilian").unwrap();
        let outline = |f: &Frame| set.outline(f);
        for down in [false, true] {
            let c = Crossing { face: Face::South, down, tile: (5, 5) };
            let i = c.facing();
            let jump = &unit.jump[i];
            let timing = Timing::with_air(jump, unit.air_fps);
            assert_eq!((timing.a0, timing.a1), (3, 5));
            let p = plan(&c, 176.0, unit, &timing, &outline);
            let (top, bottom) = if down { (p.take, p.land()) } else { (p.land(), p.take) };
            let edge = c.tile.1 as f32 * C;
            let inset = if down { 16.0 } else { 25.0 };
            let carry = CARRY * unit.speed * timing.air_len;
            assert!((edge - top.1 - inset).abs() < 0.001);
            assert!((bottom.1 - (edge + C + carry + 12.0)).abs() < 0.001);
            let planted = if down { &jump[1..timing.a0] } else { &jump[timing.a1 + 1..] };
            for f in planted.iter().chain(&unit.walk[i]) {
                assert!(top.1.round() + f.h as f32 - 1.0 - f.ay <= edge + C - crate::shadows::RISE as f32);
            }
        }
    }

    /// Henry, of the salamander jumping in a match: "Salamander is pretty far off". It crouched
    /// over the rock face, landed half on it, and had walked off a north edge before it jumped.
    #[test]
    fn a_long_body_keeps_off_the_wall_and_on_the_plateau_going_north_or_south() {
        let set = SpriteSet::shared();
        let base = 6.0 * C;
        for name in ["salamander", "triceratops", "megabeast", "caecilian", "kentrosaurus", "sauropod", "robot3"] {
            let unit = set.units.iter().find(|u| u.name == name).unwrap();
            let far = f32::from(unit.far_feet.unwrap());
            for (face, down) in [(Face::South, false), (Face::South, true), (Face::North, false), (Face::North, true)] {
                let c = Crossing { face, down, tile: (5, 5) };
                let jump = &unit.jump[c.facing()];
                let timing = Timing::with_air(jump, unit.air_fps);
                let p = plan(&c, 176.0, unit, &timing, &|f| set.outline(f));
                let planted = if down == (face == Face::South) { &jump[1..timing.a0] } else { &jump[timing.a1 + 1..] };
                let lowest = planted.iter().map(|f| f.feet.yl.max(f.feet.yr)).fold(0.0, f32::max);
                match (face, down) {
                    // Its front feet short of the wall, then all of it on the plateau.
                    (Face::South, false) => {
                        assert!(p.take.1 - far >= base, "{name}: {p:?}");
                        assert!(p.land().1 + lowest <= base - crate::shadows::RISE as f32, "{name}: {p:?}");
                    }
                    (Face::South, true) => {
                        assert!(p.take.1 + lowest <= base - crate::shadows::RISE as f32, "{name}: {p:?}");
                        assert!(p.land().1 - far >= base, "{name}: {p:?}");
                    }
                    // Its back feet on the plateau as it lands, and its front ones as it takes off.
                    (_, false) => assert!(p.land().1 - far >= base, "{name}: {p:?}"),
                    (_, true) => {
                        assert!(p.take.1 - far >= base, "{name}: {p:?}");
                        assert!(p.land().1 < base, "{name}: {p:?}");
                    }
                }
            }
        }
    }

    /// Henry, 2026-12-25, of the cliffs' sides: "And east/west?" A match draws them as straight
    /// walls, and the Megabeast's tusks and the third robot's gun lay over the rim.
    #[test]
    fn nothing_low_hangs_over_the_rim_of_a_side_cliff() {
        let set = SpriteSet::shared();
        for u in set.units.iter().filter(|u| u.name != "scout" && !u.walk[Crossing { face: Face::East, down: false, tile: (5, 5) }.facing()].is_empty()) {
            for face in [Face::East, Face::West] {
                for down in [false, true] {
                    let c = Crossing { face, down, tile: (5, 5) };
                    let l = leap(&c, u, &|f| set.outline(f));
                    let jump = &u.jump[c.facing()];
                    let frames: Vec<&Frame> = if jump.is_empty() {
                        vec![&u.stand[c.facing()]]
                    } else {
                        let t = Timing::with_air(jump, u.air_fps);
                        if down { jump[(t.a1 + 1).min(jump.len() - 1)..].iter().collect() } else { jump[1..t.a0.max(2)].iter().collect() }
                    };
                    let sgn = c.dir().0 as f32;
                    let (gap, toward) = if down { (l.land, -sgn) } else { (l.take, sgn) };
                    let over = frames.iter().flat_map(|f| set.outline(f)).filter(|&(_, h)| h < C)
                        .map(|(x, _)| toward * x - gap as f32).fold(f32::MIN, f32::max);
                    assert!(over <= 0.0, "{} {c:?}: {over} px over the rim", u.name);
                }
            }
        }
    }

    /// The buggy hops as it stands, and its front wheels were on the plateau before it did.
    #[test]
    fn a_long_body_with_no_jump_of_its_own_keeps_off_the_wall_too() {
        let set = SpriteSet::shared();
        let unit = set.units.iter().find(|u| u.name == "robot2_buggy").unwrap();
        let far = i32::from(unit.far_feet.unwrap());
        for face in [Face::South, Face::North] {
            for down in [false, true] {
                let c = Crossing { face, down, tile: (5, 5) };
                let l = leap(&c, unit, &|f| set.outline(f));
                let ahead = if c.dir().1 < 0 { l.take } else { l.land };
                assert!(ahead > far, "{c:?}: {l:?}");
            }
        }
    }

    #[test]
    fn kentrosaurus_clears_both_side_walls_without_moving_the_upper_endpoint() {
        let set = SpriteSet::shared();
        let u = set.units.iter().find(|u| u.name == "kentrosaurus").unwrap();
        for jump in &u.jump {
            let timing = Timing::with_air(jump, u.air_fps);
            assert_eq!((timing.a0, timing.a1), (4, 8));
            assert!((timing.air_len - 0.5).abs() < 0.001);
        }
        for face in [Face::East, Face::West] {
            let sign = if face == Face::East { 1. } else { -1. };
            let (rim, base) = if sign > 0. { (5. * C, 6. * C) } else { (6. * C, 5. * C) };
            for down in [false, true] {
                let c = Crossing { face, down, tile: (5, 5) };
                let t = Timing::with_air(&u.jump[c.facing()], u.air_fps);
                let p = plan(&c, 176., u, &t, &|f| set.outline(f));
                let (high, low) = if down { (p.take, p.land()) } else { (p.land(), p.take) };
                assert_eq!(sign * (rim - high.0), if down { 17. } else { 19. });
                // Compare pixel centres with the wall. Mirroring around the anchor pixel
                // shifts the required ground-point distance by one pixel.
                let jump = &u.jump[c.facing()];
                if down {
                    let tail_gap = jump[t.a1 + 1..].iter().flat_map(|f| set.outline(f))
                        .map(|(x, _)| sign * (low.0 + x - base)).fold(f32::INFINITY, f32::min);
                    assert_eq!(tail_gap, 3.);
                } else {
                    let gap = jump[1..t.a0].iter().chain(&u.walk[c.facing()])
                        .flat_map(|f| set.outline(f)).filter(|&(_, h)| h < C)
                        .map(|(x, h)| sign * (low.0 + x - base) + h.max(0.)).fold(f32::INFINITY, f32::min);
                    assert_eq!(gap, CLEAR + 12.);
                }
            }
        }
    }

    #[test]
    fn paths_end_where_the_rules_put_them() {
        let s = SpriteSet::test_units();
        let dino = &s.units[1];
        let speed = dino.speed;
        let out = |f: &Frame| s.outline(f);
        // A rock face facing south, at tile (5, 5): down lands the carried distance past it.
        let c = Crossing { face: Face::South, down: true, tile: (5, 5) };
        let t = Timing::new(&dino.jump[0]);
        let p = plan(&c, 176.0, dino, &t, &out);
        let d = CARRY * speed * t.air_len;
        assert_eq!(p.take, (176.0, 160.0));
        let land = p.land();
        assert!((land.1 - (192.0 + d)).abs() < 1e-3 && land.0 == 176.0);
        // Halfway through the air it has dropped less than half the face: it eases down.
        assert!(p.at(0.5).1 - 160.0 < 0.5 * (32.0 + d));
        // East, down: it lands a tile south, past the column.
        let c = Crossing { face: Face::East, down: true, tile: (5, 5) };
        let t = Timing::new(&dino.jump[2]);
        let p = plan(&c, 150.0, dino, &t, &out);
        assert!((p.land().1 - 182.0).abs() < 1e-3);
        assert!(p.take.0 + dino.jump[2][0].feet.x1 <= 160.0 + 1e-3, "the front foot is at the edge, not past it");
        assert!(p.land().0 > 192.0);
        // North-facing, down: it lands in the shadow, north of the edge, and the edge is
        // the cliff tile's south side.
        let c = Crossing { face: Face::North, down: true, tile: (5, 5) };
        let t = Timing::new(&dino.jump[4]);
        let p = plan(&c, 176.0, dino, &t, &out);
        assert!(p.take.1 > 192.0 && p.land().1 < 192.0 && p.land().1 > 160.0, "{p:?}");
    }

    /// With no apex, a jump eases as before: up, slowing to a stop at the top; down, falling
    /// from a standstill. With one, it rises past the top by the apex and comes down onto it,
    /// or hops up by the apex before it falls; either way it ends where it did.
    #[test]
    fn an_apex_arcs_the_jump_over_the_top() {
        for s in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert!((arc(1.0, 0.0, s) - (1.0 - (1.0 - s) * (1.0 - s))).abs() < 1e-5);
            assert!((arc(-1.0, 0.0, s) + s * s).abs() < 1e-5);
        }
        let peak = |end: f32, apex: f32| (0..=1000).map(|i| arc(end, apex, i as f32 / 1000.0)).fold(f32::MIN, f32::max);
        for (end, apex) in [(1.0, 0.5), (-1.0, 0.5), (1.0, 0.25), (-1.0, 0.25)] {
            assert!((arc(end, apex, 1.0) - end).abs() < 1e-5, "it lands where it did");
            assert!((peak(end, apex) - (f32::max(end, 0.0) + apex)).abs() < 1e-3, "it peaks by the apex over the top");
        }
        // On a path: a 16 px apex over a 32 px cliff, going up, peaks 48 px up.
        let p = JumpPath { take: (0.0, 100.0), ground: (0.0, 0.0), height: (0.0, -32.0), up: true, facing: 4, apex: 16.0 };
        let top = (0..=100).map(|i| p.at(i as f32 / 100.0).1).fold(f32::MAX, f32::min);
        assert!((top - 52.0).abs() < 0.05 && (p.land().1 - 68.0).abs() < 1e-3, "{top}");
    }

    /// Air frames shown 5 a second stay up twice as long, and only they slow down.
    #[test]
    fn held_air_frames_hang_in_the_air_longer() {
        let s = SpriteSet::test_units();
        let jump = &s.units[1].jump[0];
        let (usual, held) = (Timing::new(jump), Timing::with_air(jump, 5.0));
        assert!((held.air_len - 2.0 * usual.air_len).abs() < 1e-5);
        assert_eq!(held.air_start, usual.air_start);
        assert!((held.total - usual.total - usual.air_len).abs() < 1e-5);
    }

    const PLATEAU: &str = "\
..........
..........
..#####...
..#'''#...
..#'''#...
..#####...
..........
..........
";

    #[test]
    fn faces_and_hops_on_a_small_plateau() {
        let map = Map::parse(PLATEAU).unwrap();
        assert_eq!(face(&map, 3, 2), Some(Face::North));
        assert_eq!(face(&map, 3, 5), Some(Face::South));
        assert_eq!(face(&map, 2, 3), Some(Face::West));
        assert_eq!(face(&map, 6, 4), Some(Face::East));
        assert_eq!(face(&map, 2, 2), None, "a corner");
        let layer = Layer::new(&map, autorts_sim::terrain::WALK, 0);
        let hops = hops(&map, &layer);
        // East or west, a jump needs the face to go on a row further south (the corner
        // counts): both rows of each column, down and up.
        let ew = hops.iter().filter(|h| !h.crossing.vertical()).count();
        assert_eq!(ew, 8);
        // From below the plateau to on it: one jump, up the rock face.
        let r = route(&layer, &hops, (4, 7), (4, 3), 1);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].crossing, Crossing { face: Face::South, down: false, tile: (4, 5) });
        // Across it, from north to south: up from the shadow, then down the face.
        let r = route(&layer, &hops, (4, 0), (4, 7), 1);
        let faces: Vec<(Face, bool)> = r.iter().map(|h| (h.crossing.face, h.crossing.down)).collect();
        assert_eq!(faces, [(Face::North, false), (Face::South, true)]);
        // Around it on the low ground: no jumps.
        assert!(route(&layer, &hops, (0, 0), (0, 7), 1).is_empty());
    }
}
