//! The movement demo with sprites: the sprite test's units on a small map, to see
//! whether their animations string together in play: walking, turning and stopping.
//!
//! Henry, 2026-12-05: "we should probably do a playable movement demo to check if
//! thte animations string together acceptably as well."
//!
//! `autorts --sprites` shows its battle (`battle`): the units on two sides, mining and
//! fighting, so every animation plays where it would. What follows is the sandbox
//! (`--sandbox`), the units on one side.
//!
//! Left-click or drag to select, right-click to move, F to attack in place (the
//! Megabeast's crystal shot, the only attack so far: it lobs a crystal from its back to a
//! spot ahead, where the crystal shatters), D to attack in melee in place (the
//! Megabeast's tusk gore), S to make its special in place (the Megabeast's crest flare), G
//! to work in place until moved (the Megabeast's dig; the 1x1 beetle works in the air too,
//! poking its stick down). A walk
//! advances by distance
//! moved, one frame per stride of the unit's facing (`design/sprite-sheets.md`,
//! section 3), and a unit that stops stands in its last facing. The walks scene
//! (`walks`, `--walks`) shows every facing's walk at other paces too (`Pace`).
//!
//! The 2x2 beetle walks, and flies: T has it take off where it stands, or land. In the air
//! the sim moves it as a flier, straight over cliffs and water, and it lands where it can
//! stand, flying on to the nearest such ground first (`Wing`). Its horn flies straight,
//! point-first. Henry: "yes and make it easy for me to switch between the megabeast and the
//! beetle in the demo": in the battle, Tab swaps one for the other, then for the two side by
//! side against frogs (`battle`). The 1x1 beetle walks and flies the same way; its stone
//! flies straight too.
//!
//! The blue side's team band is blue and the red side's red. C and X cycle the blue
//! side's main colors 1 and 2 (the beetles' shells, and their crystals and wings)
//! through the skins and back to as drawn (`design/sprite-format.md`). The panel shows
//! what's selected as icons, one per kind and side.
//!
//! The scout, the Dinosaur and the Megabeast jump cliffs (`jumps`); the beetles fly over
//! them. The sim didn't know about jumps when this was made, so the demo plans a jumper's
//! way and moves it itself from the last tile before a cliff to the first one past it,
//! taking it out of the sim's hands meanwhile. The sim walks it the rest of the way.
//! Cliffs facing north are drawn as the plateau's edge with its shadow at the foot, as
//! the sprite test drew them, but the sim still has a row of cliff there, so only a
//! jumper passing through can stand in the shadow (`FIRST_PLAYABLE.md`, Stage 7).

use std::collections::VecDeque;
use std::f32::consts::{SQRT_2, TAU};
use std::sync::Arc;

use autorts_sim::map::{Map, TILE_PX, Tile};
use autorts_sim::terrain::{FLY, Pos, SUB, WALK};
use autorts_sim::world::{TICKS_PER_SECOND, UnitKind, World};

use crate::{colors, shadows};
use crate::flame::Flame;
use crate::font::{text, text_shadowed, text_width};
use crate::screens::FULLSCREEN_KEYS;
use crate::jumps::{self, Face, Hop, JumpPath, Timing};
use crate::palette::{self, Palette};
use crate::present::{FB_H, Framebuffer};
use crate::sprites::{Frame, SpriteSet, Table, UnitSprites, body_fade};
use crate::unit_art::{Colours, Shown, Skins};
use crate::view::{Camera, MINIMAP_X, MINIMAP_Y, VIEW_H, VIEW_W, draw_frame_with, minimap_size};

mod battle;
use battle::{BLUE, BODY_LIES, Battle, Fighter, RED, shot_flight};

/// Low ground around a plateau, with a ramp on its south side and a pond to the
/// south-east. 36 × 14 tiles: the plateau and the ground around it fit in one view.
const MAP: &str = "\
....................................
....................................
....................................
....................................
............##########..............
............#''''''''#..............
............#''''''''#..............
............#''''''''#..............
............#'''///''#..............
............#'''///''#..............
............####///###..............
................///.................
.............................~~~~...
.............................~~~~...
";

/// Where each unit starts: (sprite name, how many, tile).
type Spawn = (&'static str, usize, i32, i32);
const SPAWNS: [Spawn; 5] = [
    ("scout", 6, 9, 6), ("dinosaur", 2, 14, 12), ("megabeast", 1, 28, 3),
    ("beetle2", 1, 31, 8), ("beetle1", 1, 33, 10),
];

/// The script for runs without a window (`--frames`, `--screenshot`): each kind goes
/// to the next tile on its list, as one group, once it has stood still for half a
/// second, and starts over at the end. Between them the jumpers make every kind of
/// jump: the scouts up the west face, down the east, up the east and down the west;
/// the Dinosaurs up the rock face, down off the north edge, up from the shadow and
/// down the rock face, then up the east face and down the west. At each stop, a kind
/// with an attack makes it first (the Megabeast's crystal shot). A flier then takes off, or
/// lands, before the next leg, so a beetle flies a leg and walks the next: onto the
/// plateau, across it, off it, and east over the low ground.
const LEGS: [(&str, &[(i32, i32)]); 5] = [
    ("scout", &[(16, 6), (25, 7), (16, 6), (8, 7)]),
    ("dinosaur", &[(14, 7), (14, 2), (14, 12), (26, 7), (17, 6), (7, 7), (14, 12)]),
    ("megabeast", &[(17, 6), (28, 12), (28, 3)]),
    ("beetle2", &[(17, 6), (14, 6), (24, 12), (30, 8)]),
    ("beetle1", &[(19, 6), (14, 7), (25, 13), (33, 10)]),
];
/// Ticks a group stands before its next leg.
const LEG_PAUSE: u32 = 12;

/// What the Megabeast does next in the showcase.
#[derive(Clone, Copy, Debug)]
enum Beat {
    /// Walk to a tile.
    Go(i32, i32),
    /// Make its attack once.
    Fire,
    /// Work for `SHOWCASE_WORK_LOOPS` loops.
    Work,
}

/// The showcase (`--showcase`): the Megabeast walks a lap from where it starts and back,
/// firing and working at the stops in turn, for a GIF to share. Henry: "can you make a
/// little GIF for me to share of the megabeast walks sw->fires->walks sw->works->walks
/// south->fires, etc?" It starts facing north, as it ends the lap, so the lap loops.
const SHOWCASE: [Beat; 12] = [
    Beat::Go(26, 5),
    Beat::Fire,
    Beat::Go(24, 7),
    Beat::Work,
    Beat::Go(24, 9),
    Beat::Fire,
    Beat::Go(26, 7),
    Beat::Work,
    Beat::Go(28, 5),
    Beat::Fire,
    Beat::Go(28, 3),
    Beat::Work,
];
/// The beetle's showcase (`--showcase --beetle`): its jump and its work. Henry: "the fact
/// that you made a take-off actually solves jumping. we can use take-off then land for
/// jumping", then "do the jump and the work". It walks onto the plateau, taking off at the
/// east face, flying across and landing, and rakes; off the north edge the same way, and
/// fires; then east and back over the low ground, raking and firing.
const BEETLE_SHOWCASE: [Beat; 8] = [
    Beat::Go(18, 6),
    Beat::Work,
    Beat::Go(17, 2),
    Beat::Fire,
    Beat::Go(25, 3),
    Beat::Work,
    Beat::Go(25, 7),
    Beat::Fire,
];
/// How many times the dig loops at a showcase stop.
const SHOWCASE_WORK_LOOPS: usize = 2;
/// Ticks the Megabeast stands between showcase beats.
const SHOWCASE_PAUSE: u32 = 6;

/// How fast a walk plays. One frame per stride measured in each facing keeps the feet
/// planted, but the test sprites' strides differ by facing (the rigged Megabeast's 1 px
/// north and south and 2.9 east and west, the Dinosaur's 4.6 and 10.1), so their legs move
/// faster in some facings than others. One pace in every facing keeps the legs even,
/// and the feet slide where the stride differs. The walks scene (`--walks`) shows the
/// three side by side. (Henry's remark that the Megabeast moved differently by facing
/// turned out to be about its gait, not its pace: `design/sprite-sheets.md`.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// One frame per the stride measured in each facing, as the demo first played.
    ByFacing,
    /// One frame per the east and west stride, in every facing: the feet stay planted
    /// side on.
    Side,
    /// One frame per the stride averaged over the eight facings, in every facing.
    Average,
}

impl Pace {
    pub const ALL: [Pace; 3] = [Pace::ByFacing, Pace::Side, Pace::Average];

    fn strides(self, s: &UnitSprites) -> [f32; 8] {
        match self {
            Pace::ByFacing => s.stride,
            Pace::Side => [s.stride[2]; 8],
            Pace::Average => [s.stride.iter().sum::<f32>() / 8.0; 8],
        }
    }

    fn label(self) -> &'static str {
        match self {
            Pace::ByFacing => "PACE BY FACING, AS BEFORE",
            Pace::Side => "ONE PACE: SIDE-ON STRIDE",
            Pace::Average => "ONE PACE: AVERAGE STRIDE",
        }
    }
}

/// The pace the demo plays. Henry, watching the scout in the walks scene: "The right two
/// look good. The left one indeed has uneven stride pace." Of the two one-pace columns,
/// the side-on stride keeps the feet planted side on, where sliding shows most, and is
/// the pace the Dinosaur's east walk passed at in the mocks (Claude's pick).
const PACE: Pace = Pace::Side;

/// The walks scene's map is a band per unit, each a view high.
const WALKS_BAND: i32 = 13;

/// A unit in the walks scene walks an octagon, one side per facing, clockwise from east.
#[derive(Clone, Debug)]
struct Circuit {
    corners: [(f32, f32); 8],
    /// The corner it's walking to.
    next: usize,
}

/// Ticks a unit must stand still before it's drawn standing, so a one-tick stall
/// mid-walk doesn't flicker to the standing pose.
const STAND_AFTER: u32 = 3;
/// How far, in degrees, the heading must stray from the facing before it changes,
/// beyond the half-octant, so a unit heading along a boundary doesn't flicker.
const TURN_SLACK: f32 = 8.0;

/// Where a flier is: on the ground, in the air, or on its way between them. It takes off and
/// lands in place, as its landing's frames show it (the take-off is the landing played
/// backwards), and the sim moves it as a flier (`FLY`) only once it's up.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wing {
    Ground,
    /// Taking off, ticks in.
    Rising(u32),
    Up,
    /// Flying to the nearest ground it can stand on, to land there.
    Seeking,
    /// Landing, ticks in.
    Falling(u32),
}

impl Wing {
    /// Whether it's off the ground, or on its way up or down: it's drawn over the units on the
    /// ground, with its shadow under it, and dies as fliers do.
    fn off(self) -> bool {
        self != Wing::Ground
    }

    /// Whether it's in the air, flying or hovering, where it can act.
    fn up(self) -> bool {
        matches!(self, Wing::Up | Wing::Seeking)
    }

    /// Whether it's taking off or landing: it can't do anything else meanwhile.
    fn turning(self) -> bool {
        matches!(self, Wing::Rising(_) | Wing::Falling(_))
    }
}

/// How one unit looks: which way it faces and where it is in its walk.
#[derive(Clone, Debug)]
struct Look {
    facing: usize,
    /// The facing it's turning toward, one octant a tick.
    want: usize,
    /// Walk frames advanced, by distance.
    phase: f32,
    /// How far it moves per walk frame, per facing (see `Pace`).
    stride: [f32; 8],
    /// Ticks since it last moved under its own power.
    still: u32,
    /// Its position last tick, and its smoothed velocity, in world pixels.
    last: (f32, f32),
    vel: (f32, f32),
    /// The jump frame showing, while it jumps.
    air: Option<usize>,
    /// Which act it makes (an attack or its special), and ticks into it, while it acts.
    act: Option<(Act, u32)>,
    /// Ticks into its work, while it works: it loops until the unit moves.
    work: Option<u32>,
    /// Ticks since it died, once it has: its death plays, then it lies there a while.
    dead: Option<u32>,
    /// A flier's place: on the ground or in the air.
    wing: Wing,
    /// Ticks of its life, for its wing beats.
    beat: u32,
    /// An order given while it took off or landed, for once it has.
    then: Option<Pos>,
}

impl Look {
    fn new(facing: usize, stride: [f32; 8], still: u32, last: (f32, f32)) -> Look {
        Look { facing, want: facing, phase: 0.0, stride, still, last, vel: (0.0, 0.0), air: None, act: None, work: None, dead: None, wing: Wing::Ground, beat: 0, then: None }
    }
}

/// What a unit does once, in place: its attacks (its crystal shot, say, or its gore) and its
/// special (its crest flare).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Ranged,
    Melee,
    Special,
}

impl Act {
    fn frame(self, s: &UnitSprites, air: bool, ticks: u32) -> usize {
        if air {
            return act_frame(ticks);
        }
        let fps = match self {
            Act::Ranged => s.ground_fps.ranged,
            Act::Melee => s.ground_fps.melee,
            Act::Special => s.ground_fps.special,
        };
        (ticks * fps / TICKS_PER_SECOND) as usize
    }

    /// Its frames in each facing for a kind of unit, on the ground or in the air.
    fn frames(self, s: &UnitSprites, air: bool) -> &[Vec<Frame>; 8] {
        match (self, air) {
            (Act::Ranged, false) => &s.attack,
            (Act::Melee, false) => &s.melee,
            (Act::Special, false) => &s.special,
            (Act::Ranged, true) => &s.air_attack,
            (Act::Melee, true) => &s.air_melee,
            (Act::Special, true) => &s.air_special,
        }
    }
}

/// Attacks and work play at the rate the sprite test's previews showed them.
const ACT_FPS: u32 = 10;

/// A unit's work: on the ground, or in the air if it's up there (empty if it can't work
/// where it is).
fn work_frames(s: &UnitSprites, air: bool) -> &[Vec<Frame>; 8] {
    if air { &s.air_work } else { &s.work }
}

fn work_index(s: &UnitSprites, air: bool, t: u32) -> usize {
    if air { act_frame(t) } else { s.work_frame(u64::from(t)) }
}

/// The default action frame `t` ticks in.
fn act_frame(t: u32) -> usize {
    (t * ACT_FPS / TICKS_PER_SECOND) as usize
}

/// The crystal shot's flight, as the preview Henry picked it from showed it
/// (`art-tests/nano-banana-sprites/projectile.py`): launched as the ranged attack reaches
/// its third frame, from the burst on its back (the sprites' `launch`); lobbed to a spot
/// `SHOT_RANGE` px ahead in `SHOT_TICKS`, rising `SHOT_APEX` px above the straight line at
/// the top; tumbling a turn every `SHOT_TICKS_PER_TURN` ticks, timed to come down upright as its impact starts. Henry
/// picked "Tumbling crystal" and "Lobbed in an arc", then crystal 3 ("i think 3 will work as
/// long as we make an impact effect") and "Impact 1". The range is Claude's pick.
const SHOT_RANGE: f32 = 192.0;
const SHOT_TICKS: u32 = 18;
const SHOT_APEX: f32 = 44.0;
const SHOT_TICKS_PER_TURN: u32 = 2;
/// In the battle, what a crystal takes off each enemy it lands on, and how far past where it
/// lands it reaches, to a unit's edge (Claude's numbers).
const SHOT_DAMAGE: i32 = 40;
const SPLASH_REACH: f32 = 14.0;

/// A projectile in the air.
#[derive(Clone, Copy, Debug)]
struct Shot {
    /// The sprite of the unit that fired it, for its frames, and its side.
    sprite: usize,
    owner: u8,
    /// What it takes off the other side's units where it lands (in the battle).
    damage: i32,
    /// Ticks in flight, and how high it rises above the straight line at the top.
    ticks: u32,
    apex: f32,
    /// Its shadow's start and end on the ground, in world pixels.
    from: (f32, f32),
    to: (f32, f32),
    /// How high above its shadow it starts.
    lift: f32,
    /// Ticks in the air.
    t: u32,
    /// A straight shot (the beetle's horn): how high over the spot it strikes. It comes down to
    /// there in a straight line, point-first, instead of lobbed and tumbling.
    strike: Option<f32>,
}

impl Shot {
    fn flame(&self, set: &SpriteSet, tables: &[[Table; 2]]) -> Option<Flame> {
        let table = &tables[self.sprite][0];
        Flame::launch(set, &set.units[self.sprite], (self.from.0, self.from.1 - self.lift),
            self.ticks, ACT_FPS as f32 / TICKS_PER_SECOND as f32, |i| table[i as usize])
    }

    /// Where it is now: its shadow on the ground, and how high above it.
    fn place(&self) -> ((f32, f32), f32) {
        let u = self.t as f32 / self.ticks as f32;
        let ground = (self.from.0 + (self.to.0 - self.from.0) * u, self.from.1 + (self.to.1 - self.from.1) * u);
        match self.strike {
            Some(h) => (ground, self.lift + (h - self.lift) * u),
            None => (ground, self.lift * (1.0 - u) + 4.0 * self.apex * u * (1.0 - u)),
        }
    }

    /// Its frame, of `n`: a straight shot's turn for its heading on the screen, from where it
    /// leaves to where it strikes (clockwise from east, as the screen's y runs down); a lobbed
    /// one's tumble.
    fn frame(&self, n: usize) -> usize {
        match self.strike {
            Some(h) => {
                let (dx, dy) = (self.to.0 - self.from.0, (self.to.1 - h) - (self.from.1 - self.lift));
                let a = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                (a / (360.0 / n as f32)).round() as usize % n
            }
            None => self.turn(n),
        }
    }

    /// Its tumble frame, of `n` turns: counted back from upright as it lands, spinning
    /// forward, clockwise flying right and the other way flying left.
    fn turn(&self, n: usize) -> usize {
        let back = ((self.ticks - self.t).saturating_sub(1) / SHOT_TICKS_PER_TURN) as usize % n;
        let k = (n - back) % n;
        if self.to.0 < self.from.0 { (n - k) % n } else { k }
    }
}

/// A projectile's impact, playing where it landed.
#[derive(Clone, Copy, Debug)]
struct Hit {
    sprite: usize,
    flame: Option<Flame>,
    at: (f32, f32),
    t: u32,
}

/// The impact frame `t` ticks in: a straight shot's plays at its own rate, a crystal's at the
/// acts' rate.
fn hit_frame(s: &UnitSprites, t: u32) -> usize {
    match s.straight {
        Some((_, ticks, _)) => (t / ticks.max(1)) as usize,
        None => act_frame(t),
    }
}

/// A jumper on its way somewhere with cliffs to jump.
#[derive(Clone, Debug)]
struct Trip {
    /// The jumps still to make.
    hops: VecDeque<Hop>,
    /// Where it's going in the end.
    target: Pos,
    /// How far across the cliff from the middle of the tile it jumps, so a group
    /// doesn't all jump at one spot.
    spread: f32,
    phase: Phase,
    /// An order given while it was jumping, for once it's landed.
    next: Option<Pos>,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    /// The sim walks it to the tile it jumps from.
    Walk,
    /// The demo walks it straight to the takeoff point.
    Approach(JumpPath),
    /// In the jump, and how many ticks in.
    Jump(JumpPath, u32),
    /// Walking on from the landing, until it's on ground the sim lets it stand on.
    Out((f32, f32)),
    /// A flier's jump: taking off at the edge, flying across, and landing beyond (`Wing`).
    Fly,
}

/// What moved a unit this tick, for how it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Motion {
    /// The sim, or nothing.
    Sim,
    /// The demo walked it.
    Walked,
    /// It's jumping: the frame, and the facing.
    Air(usize, usize),
}

const C: f32 = TILE_PX as f32;

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn to_pos(p: (f32, f32)) -> Pos {
    Pos::new((p.0 * SUB as f32).round() as i32, (p.1 * SUB as f32).round() as i32)
}

pub struct SpriteDemo {
    pub world: World,
    sprites: SpriteSet,
    shadows: shadows::Shadows,
    /// Each sim kind's sprite: a sprite's own kind walks, and a flier has a second kind for
    /// the air, which the sim moves as a flier.
    skin: Vec<usize>,
    /// Each sprite's kind in the air, if it flies.
    air_kind: Vec<Option<usize>>,
    /// Each sprite unit's jump timing per facing, if it jumps.
    timings: Vec<Vec<Option<Timing>>>,
    /// The jumps units can make, per sim layer.
    hops: Vec<Vec<Hop>>,
    /// One per unit, in the world's order.
    looks: Vec<Look>,
    trips: Vec<Option<Trip>>,
    selected: Vec<u32>,
    scripted: bool,
    /// Per group in `LEGS`: the next leg, how long the group has stood still, whether it
    /// has attacked at this stop, and whether its fliers have taken off or landed there.
    legs: Vec<(usize, u32, bool, bool)>,
    /// A move order's target, shown for a moment: world pixels and ticks left.
    flash: Option<(i32, i32, u32)>,
    /// The blue side's main colors 1 and 2, as places in `colors::SKINS`, or None for as drawn
    /// (C and X cycle them). Its team band is blue, the red side's red; the red side is otherwise
    /// as drawn.
    skins: [Option<usize>; 2],
    /// The colours for the units and patches in those skins, and each sprite's on each side,
    /// and the patches' (`wear`).
    colours: Arc<Colours>,
    tables: Vec<[Table; 2]>,
    patch: Table,
    /// In the walks scene, each unit's circuit, and the columns' labels (world pixels).
    circuits: Vec<Option<Circuit>>,
    labels: Vec<(i32, i32, String)>,
    /// In the showcase, the next beat and how long its unit has stood ready for it; the unit
    /// (its sprite) and its lap.
    showcase: Option<(usize, u32)>,
    star: (&'static str, &'static [Beat]),
    /// Projectiles in the air, and their impacts.
    shots: Vec<Shot>,
    hits: Vec<Hit>,
    /// In the battle (`battle`), each unit's part in the fight, and the round.
    fighters: Vec<Fighter>,
    battle: Option<Battle>,
}

fn px(p: Pos) -> (f32, f32) {
    (p.x as f32 / SUB as f32, p.y as f32 / SUB as f32)
}

/// The facing nearest a heading, unless the heading is still close to the current one.
fn facing_toward(v: (f32, f32), current: usize) -> usize {
    // 0° is south, 90° east: facings go clockwise on screen from south.
    let a = v.0.atan2(v.1).to_degrees().rem_euclid(360.0);
    let off = ((a - current as f32 * 45.0).rem_euclid(360.0) + 180.0).rem_euclid(360.0) - 180.0;
    if off.abs() <= 22.5 + TURN_SLACK { current } else { (a / 45.0).round() as usize % 8 }
}

/// One octant from `from` toward `to`, the short way round.
fn turn_one(from: usize, to: usize) -> usize {
    match (to + 8 - from) % 8 {
        0 => from,
        1..=4 => (from + 1) % 8,
        _ => (from + 7) % 8,
    }
}

/// A test unit's circle, by its size: the game's before each unit's circle came from its
/// sprite (2026-12-11), kept here because the demo's laps and battles were laid out for them.
fn radius_px(size: u32) -> i32 {
    match size {
        0 | 1 => 8,
        2 => 11,
        3 => 16,
        _ => 22,
    }
}

/// The colours for the sprites and the matter patches, each sprite's on each side (the blue
/// side's in its skins, the red side's as drawn), and the patches'.
fn wear(sprites: &SpriteSet, skins: [Option<usize>; 2]) -> (Arc<Colours>, Vec<[Table; 2]>, Table) {
    let blue: Skins = skins.map(|s| s.map(|i| colors::SKINS[i].1));
    let mut shown = Shown::default();
    shown.matter_patches();
    for s in &sprites.units {
        shown.palette(s.palette, blue);
        shown.palette(s.palette, [None; 2]);
    }
    let c = Colours::of(&shown);
    let tables = sprites.units.iter().map(|s| [c.table(s.palette, blue, 0), c.table(s.palette, [None; 2], 1)]).collect();
    let patch = c.table(sprites.terrain(), [None; 2], 0);
    (c, tables, patch)
}

impl SpriteDemo {
    /// The demo. With `scripted`, the units follow `LEGS`, for runs without a window.
    pub fn new(scripted: bool) -> SpriteDemo {
        Self::from_spawns(scripted, &SPAWNS)
    }

    /// Place the extra jumpers beside different cliffs in the interactive sandbox.
    /// Keep the scripted runs, showcases and battles on their original roster.
    pub fn sandbox() -> SpriteDemo {
        let mut spawns = SPAWNS.to_vec();
        spawns.push(("caecilian", 1, 20, 12));
        spawns.push(("kentrosaurus", 1, 8, 9));
        spawns.push(("giraffe_beetle", 1, 25, 8));
        spawns.push(("cube_worker", 1, 25, 6));
        spawns.push(("oct_skirmisher", 1, 25, 4));
        spawns.push(("ico_mage", 1, 25, 2));
        spawns.push(("dod_guard", 1, 25, 10));
        spawns.push(("tetra_rider", 1, 28, 7));
        Self::from_spawns(false, &spawns)
    }

    fn from_spawns(scripted: bool, spawns: &[Spawn]) -> SpriteDemo {
        let mut sprites = SpriteSet::test_units();
        sprites.units.retain(|s| spawns.iter().any(|&(name, ..)| s.name == name));
        Self::with_sprites(scripted, sprites, spawns)
    }

    fn with_sprites(scripted: bool, sprites: SpriteSet, spawns: &[Spawn]) -> SpriteDemo {
        let kind = |s: &UnitSprites, air: bool| UnitKind {
            id: if air { format!("{}_air", s.name) } else { s.name.clone() },
            name: shown_name(&s.name).to_string(),
            radius: radius_px(s.size) * SUB,
            speed: ((if air { s.fly_speed } else { s.speed }) * SUB as f32 / TICKS_PER_SECOND as f32).round() as i32,
            mask: if air { FLY } else { WALK },
            layer: 0, leaps: Default::default(),
        };
        let mut kinds: Vec<UnitKind> = sprites.units.iter().map(|s| kind(s, false)).collect();
        let mut skin: Vec<usize> = (0..kinds.len()).collect();
        let mut air_kind = vec![None; kinds.len()];
        for (k, s) in sprites.units.iter().enumerate().filter(|(_, s)| s.flies()) {
            air_kind[k] = Some(kinds.len());
            kinds.push(kind(s, true));
            skin.push(k);
        }
        let mut world = World::new(Map::parse(MAP).expect("the sprite demo's map"), kinds);
        for &(name, n, tx, ty) in spawns {
            // A block centred on the tile.
            let sprite = world.kind_index(name).expect("a test unit");
            let s = &sprites.units[sprite];
            let k = if s.walks() { sprite } else { air_kind[sprite].expect("an air-only sprite") };
            let step = ((2 * radius_px(s.size) + 6) * SUB) as f32;
            let side = (n as f32).sqrt().ceil() as usize;
            let rows = n.div_ceil(side);
            for i in 0..n {
                let c = Pos::tile_center(tx, ty);
                let ox = ((i % side) as f32 - (side - 1) as f32 / 2.0) * step;
                let oy = ((i / side) as f32 - (rows - 1) as f32 / 2.0) * step;
                world.spawn(k, 1, Pos::new(c.x + ox as i32, c.y + oy as i32));
            }
        }
        let looks = world.units.iter().map(|u| {
            let mut look = Look::new(0, PACE.strides(&sprites.units[skin[u.kind]]), STAND_AFTER, px(u.pos));
            if world.kinds[u.kind].flies() { look.wing = Wing::Up; }
            look
        }).collect();
        let timings = sprites
            .units
            .iter()
            .map(|s| s.jump.iter().map(|j| (!j.is_empty()).then(|| Timing::with_air(j, s.air_fps))).collect())
            .collect();
        let hops = world.layers.iter().map(|l| jumps::hops(&world.map, l)).collect();
        let trips = vec![None; world.units.len()];
        let legs = vec![(0, 0, false, false); LEGS.len()];
        let circuits = vec![None; world.units.len()];
        let (colours, tables, patch) = wear(&sprites, [None; 2]);
        SpriteDemo {
            world, colours, tables, patch, sprites, shadows: shadows::Shadows::default(), skin, air_kind, timings, hops, looks, trips,
            selected: Vec::new(), scripted, legs, flash: None, skins: [None; 2], circuits, labels: Vec::new(),
            showcase: None, star: ("megabeast", &SHOWCASE), shots: Vec::new(), hits: Vec::new(),
            fighters: Vec::new(), battle: None,
        }
    }

    /// The showcase (`--showcase`): the Megabeast's lap of `SHOWCASE`, the other units
    /// standing where they start; with `beetle`, the beetle's of `BEETLE_SHOWCASE`. It has
    /// walked one lap already, and has just set off on the next: the sim stops a unit short
    /// of its target, so the first lap doesn't end where it starts, but every lap after it
    /// ends where it began.
    pub fn showcase(beetle: bool) -> SpriteDemo {
        let mut d = SpriteDemo::new(false);
        d.star = if beetle { ("beetle2", &BEETLE_SHOWCASE) } else { ("megabeast", &SHOWCASE) };
        let i = d.star();
        (d.looks[i].facing, d.looks[i].want) = (4, 4);
        d.showcase = Some((0, 0));
        while d.showcase.is_some_and(|(beat, _)| beat <= d.star.1.len()) {
            d.step();
        }
        d
    }

    /// The showcase's unit's index in the world.
    fn star(&self) -> usize {
        let id = self.ids_of(self.star.0)[0];
        self.world.units.iter().position(|u| u.id == id).expect("the showcase's unit")
    }

    /// The showcase's next beat, once its unit has stood ready for it a moment.
    fn showcase_step(&mut self) {
        let Some((beat, ready)) = self.showcase else { return };
        let i = self.star();
        let (u, l) = (&self.world.units[i], &self.looks[i]);
        // Not on a jump, nor taking off or landing.
        let idle = !u.is_moving() && l.still >= STAND_AFTER && l.act.is_none() && l.work.is_none() && self.trips[i].is_none() && l.wing == Wing::Ground;
        let ready = if idle { ready + 1 } else { 0 };
        if ready < SHOWCASE_PAUSE {
            self.showcase = Some((beat, ready));
            return;
        }
        let id = u.id;
        let lap = self.star.1;
        match lap[beat % lap.len()] {
            Beat::Go(tx, ty) => self.order(&[id], Pos::tile_center(tx, ty)),
            Beat::Fire => self.act(&[id], Act::Ranged),
            Beat::Work => {
                self.world.order_stop(&[id]);
                self.looks[i].work = Some(0);
            }
        }
        self.showcase = Some((beat + 1, 0));
    }

    /// The walks scene (`--walks`): each unit walking its eight facings in turn, once
    /// for each `Pace`, to compare them. Henry: "I didn't get to see the different
    /// directions of the other two unit's walks." Each ground sprite gets a band with a
    /// column per pace, including the dinosaur set below the original five units.
    pub fn walks() -> SpriteDemo {
        let mut sprites = SpriteSet::test_units();
        sprites.units.retain(UnitSprites::walks);
        let mut d = Self::with_sprites(false, sprites, &[]);
        let rows = d.sprites.units.len() as i32 * WALKS_BAND + 1;
        let map: String = (0..rows).map(|_| ".".repeat(30) + "\n").collect();
        let mut world = World::new(Map::parse(&map).expect("the walks scene's map"), d.world.kinds.clone());
        let (mut circuits, mut labels, mut looks) = (Vec::new(), Vec::new(), Vec::new());
        for (k, s) in d.sprites.units.iter().enumerate() {
            let top = (k as i32 * WALKS_BAND * TILE_PX) as f32;
            // A side takes the scouts and the Megabeast a second and a half or so.
            let side = (s.speed * 1.6).min(80.0);
            for (m, pace) in Pace::ALL.into_iter().enumerate() {
                let (cx, cy) = (160.0 + 320.0 * m as f32, top + 240.0);
                let mut corners = [(cx - side / 2.0, cy - side * (1.0 + SQRT_2) / 2.0); 8];
                for j in 1..8 {
                    // East, then south-east and on round: y is down, so the angle turns clockwise.
                    let a = (j - 1) as f32 * TAU / 8.0;
                    corners[j] = (corners[j - 1].0 + side * a.cos(), corners[j - 1].1 + side * a.sin());
                }
                world.spawn(k, 1, to_pos(corners[0]));
                circuits.push(Some(Circuit { corners, next: 1 }));
                labels.push((320 * m as i32 + 8, top as i32 + 8, format!("{}: {}", s.name.to_uppercase(), pace.label())));
                looks.push(Look::new(2, pace.strides(s), 0, corners[0]));
            }
        }
        // The scene moves them itself, so the sim leaves them be.
        for u in &mut world.units {
            u.hidden = true;
        }
        d.hops = world.layers.iter().map(|l| jumps::hops(&world.map, l)).collect();
        d.trips = vec![None; world.units.len()];
        (d.world, d.looks, d.circuits, d.labels) = (world, looks, circuits, labels);
        d
    }

    /// Moves a unit on its circuit for one tick, at its walking speed.
    fn walk_circuit(&mut self, i: usize) -> Motion {
        let Some(mut c) = self.circuits[i].take() else { return Motion::Sim };
        let mut p = px(self.world.units[i].pos);
        let mut left = self.sprite(i).speed / TICKS_PER_SECOND as f32;
        while left > 1e-4 {
            let to = c.corners[c.next];
            let d = dist(p, to);
            if d <= left {
                (p, left, c.next) = (to, left - d, (c.next + 1) % 8);
            } else {
                p = (p.0 + (to.0 - p.0) * left / d, p.1 + (to.1 - p.1) * left / d);
                left = 0.0;
            }
        }
        self.set_pos(i, p);
        self.circuits[i] = Some(c);
        Motion::Walked
    }

    fn jumps(&self, kind: usize) -> bool {
        self.timings[self.skin[kind]].iter().all(|t| t.is_some())
    }

    /// Where the sim walks a unit to before a jump: the middle of the tile it jumps
    /// from, moved across by its spread.
    fn approach(hop: &Hop, spread: f32) -> (f32, f32) {
        let (fx, fy) = (hop.from.0 as f32 * C + C / 2.0, hop.from.1 as f32 * C + C / 2.0);
        if hop.crossing.vertical() { (hop.crossing.tile.0 as f32 * C + C / 2.0 + spread, fy) } else { (fx, fy + spread) }
    }

    /// Where a flier lands from its jump: the middle of the tile it walks on to, moved across
    /// by its spread, as `approach` has it on the near side. East or west, further on if its
    /// standing picture would hang over the cliff there (`jumps::flier_lands_x`).
    fn beyond(&self, kind: usize, hop: &Hop, spread: f32) -> (f32, f32) {
        let ty = hop.to.1 as f32 * C + C / 2.0;
        if hop.crossing.vertical() {
            return (hop.crossing.tile.0 as f32 * C + C / 2.0 + spread, ty);
        }
        let stand = &self.sprites.units[self.skin[kind]].stand[hop.crossing.facing()];
        (jumps::flier_lands_x(&hop.crossing, stand, &|fr: &Frame| self.sprites.outline(fr)), ty + spread)
    }

    /// Where a unit takes off and lands for a jump.
    fn plan_hop(&self, kind: usize, hop: &Hop, spread: f32) -> JumpPath {
        let s = &self.sprites.units[self.skin[kind]];
        let f = hop.crossing.facing();
        let lateral = if hop.crossing.vertical() { Self::approach(hop, spread).0 } else { Self::approach(hop, spread).1 };
        let outline = |fr: &Frame| self.sprites.outline(fr);
        jumps::plan(&hop.crossing, lateral, s, self.timings[self.skin[kind]][f].as_ref().unwrap(), &outline)
    }

    /// Orders units to a point. Those that jump and have cliffs to jump on the way go
    /// on a trip, each to its own spot near the point, as they stood in the group; the
    /// rest go as one group, as the sim moves them.
    fn order(&mut self, ids: &[u32], target: Pos) {
        let idx: Vec<usize> = ids.iter().filter_map(|&id| self.world.units.iter().position(|u| u.id == id)).collect();
        if idx.is_empty() {
            return;
        }
        let n = idx.len() as f32;
        let mid = idx.iter().fold((0.0, 0.0), |a, &i| {
            let p = px(self.world.units[i].pos);
            (a.0 + p.0 / n, a.1 + p.1 / n)
        });
        let mut plain = Vec::new();
        for (k, &i) in idx.iter().enumerate() {
            let spread = ((k % 3) as f32 - 1.0) * 9.0;
            let p = px(self.world.units[i].pos);
            let off = (p.0 - mid.0, p.1 - mid.1);
            let shrink = (40.0 / off.0.hypot(off.1).max(1.0)).min(1.0);
            let own = Pos::new(target.x + (off.0 * shrink * SUB as f32) as i32, target.y + (off.1 * shrink * SUB as f32) as i32);
            // In the middle of a jump: it lands first. Taking off or landing: it finishes.
            if let Some(t) = self.trips[i].as_mut()
                && !matches!(t.phase, Phase::Walk)
            {
                t.next = Some(own);
                continue;
            }
            if self.looks[i].wing.turning() {
                self.looks[i].then = Some(own);
                continue;
            }
            // On its way down: it flies on instead.
            if self.looks[i].wing == Wing::Seeking {
                self.looks[i].wing = Wing::Up;
            }
            self.trips[i] = None;
            if !self.send(i, own, spread) {
                plain.push(self.world.units[i].id);
            }
        }
        if !plain.is_empty() {
            self.world.order_move(&plain, target);
        }
    }

    /// Starts a jumper on a trip, if its way has cliffs to jump. False if it walks. A flier on
    /// the ground jumps by flying (`Phase::Fly`).
    fn send(&mut self, i: usize, target: Pos, spread: f32) -> bool {
        let u = &self.world.units[i];
        let flier = self.sprite(i).flies() && self.looks[i].wing == Wing::Ground && self.looks[i].dead.is_none();
        if !self.jumps(u.kind) && !flier {
            return false;
        }
        let li = self.world.kinds[u.kind].layer;
        let layer = &self.world.layers[li];
        let (ux, uy) = u.pos.tile();
        let (gx, gy) = target.tile();
        let (Some(start), Some(goal)) = (layer.nearest_open(ux, uy), layer.nearest_open(gx, gy)) else { return false };
        let hops = jumps::route(layer, &self.hops[li], start, goal, u.id);
        if hops.is_empty() {
            return false;
        }
        let id = u.id;
        self.world.order_move(&[id], to_pos(Self::approach(&hops[0], spread)));
        self.trips[i] = Some(Trip { hops: hops.into(), target, spread, phase: Phase::Walk, next: None });
        true
    }

    fn set_pos(&mut self, i: usize, p: (f32, f32)) {
        self.world.units[i].pos = to_pos(p);
    }

    /// Moves a jumper on its trip for one tick, before the sim steps.
    fn drive(&mut self, i: usize) -> Motion {
        let Some(mut trip) = self.trips[i].take() else { return Motion::Sim };
        let (id, kind) = (self.world.units[i].id, self.world.units[i].kind);
        let v = self.sprites.units[self.skin[kind]].speed / TICKS_PER_SECOND as f32;
        let p = px(self.world.units[i].pos);
        let hop = trip.hops[0];
        let motion = match trip.phase {
            Phase::Walk => {
                let a = Self::approach(&hop, trip.spread);
                let d = dist(p, a);
                let r = self.world.kinds[kind].radius as f32 / SUB as f32;
                let moving = self.world.units[i].is_moving();
                // A carried object can put takeoff before the centre of the approach tile.
                // Let the jump planner handle the last half tile so the unit never backs up.
                let c = &hop.crossing;
                let early = !c.down && !c.vertical() && self.sprite(i).rim_clearance.is_some();
                let handoff = if early { (r + 2.).max(C / 2.) } else { r + 2. };
                if d <= handoff + v || !moving {
                    if d > 3.0 * C {
                        // It couldn't get there: let it be.
                        return Motion::Sim;
                    }
                    if !self.jumps(kind) {
                        // A flier takes off here, flies across, and lands beyond. Henry: "we
                        // can use take-off then land for jumping."
                        self.world.order_stop(&[id]);
                        self.take_off(i);
                        if self.looks[i].wing != Wing::Ground {
                            self.looks[i].then = Some(to_pos(self.beyond(kind, &hop, trip.spread)));
                            trip.phase = Phase::Fly;
                            self.trips[i] = Some(trip);
                        }
                        return Motion::Sim;
                    }
                    let path = self.plan_hop(kind, &hop, trip.spread);
                    self.world.order_stop(&[id]);
                    self.world.units[i].hidden = true;
                    trip.phase = Phase::Approach(path);
                }
                Motion::Sim
            }
            Phase::Approach(path) => {
                let d = dist(p, path.take);
                if d <= v {
                    self.set_pos(i, path.take);
                    trip.phase = Phase::Jump(path, 0);
                } else {
                    self.set_pos(i, (p.0 + (path.take.0 - p.0) * v / d, p.1 + (path.take.1 - p.1) * v / d));
                }
                Motion::Walked
            }
            Phase::Jump(path, k) => {
                let timing = self.timings[self.skin[kind]][path.facing].as_ref().unwrap();
                let t = k as f32 / TICKS_PER_SECOND as f32;
                if t >= timing.total {
                    let (dx, dy) = hop.crossing.dir();
                    let land = path.land();
                    self.set_pos(i, (land.0 + dx as f32 * v, land.1 + dy as f32 * v));
                    trip.phase = Phase::Out((dx as f32, dy as f32));
                    Motion::Walked
                } else {
                    let (at, frame) = (path.at(timing.air_share(t)), timing.frame_at(t));
                    self.set_pos(i, at);
                    trip.phase = Phase::Jump(path, k + 1);
                    Motion::Air(frame, path.facing)
                }
            }
            Phase::Fly => {
                match self.looks[i].wing {
                    // There: it lands, where it can stand (`land`). The sim stops it short of
                    // the spot, by up to its radius, so it flies the rest itself first: short,
                    // it would come down with its back over the cliff.
                    Wing::Up if !self.world.units[i].is_moving() => {
                        let spot = self.beyond(kind, &hop, trip.spread);
                        let (d, fv) = (dist(p, spot), self.sprites.units[self.skin[kind]].fly_speed / TICKS_PER_SECOND as f32);
                        if d > fv {
                            self.set_pos(i, (p.0 + (spot.0 - p.0) * fv / d, p.1 + (spot.1 - p.1) * fv / d));
                            self.trips[i] = Some(trip);
                            return Motion::Walked;
                        }
                        self.set_pos(i, spot);
                        self.land(i);
                    }
                    // Down: on with the trip, as from a jump's landing.
                    Wing::Ground => {
                        trip.hops.pop_front();
                        if let Some(next) = trip.next.take() {
                            if !self.send(i, next, trip.spread) {
                                self.world.order_move(&[id], next);
                            }
                            return Motion::Sim;
                        }
                        match trip.hops.front() {
                            None => {
                                self.world.order_move(&[id], trip.target);
                                return Motion::Sim;
                            }
                            Some(next) => {
                                self.world.order_move(&[id], to_pos(Self::approach(next, trip.spread)));
                                trip.phase = Phase::Walk;
                            }
                        }
                    }
                    _ => {}
                }
                Motion::Sim
            }
            Phase::Out(dir) => {
                let layer = &self.world.layers[self.world.kinds[kind].layer];
                if layer.open_at(self.world.units[i].pos) {
                    self.world.units[i].hidden = false;
                    trip.hops.pop_front();
                    if let Some(next) = trip.next.take() {
                        if !self.send(i, next, trip.spread) {
                            self.world.order_move(&[id], next);
                        }
                        return Motion::Walked;
                    }
                    match trip.hops.front() {
                        None => {
                            self.world.order_move(&[id], trip.target);
                            return Motion::Walked;
                        }
                        Some(next) => {
                            self.world.order_move(&[id], to_pos(Self::approach(next, trip.spread)));
                            trip.phase = Phase::Walk;
                        }
                    }
                } else {
                    self.set_pos(i, (p.0 + dir.0 * v, p.1 + dir.1 * v));
                }
                Motion::Walked
            }
        };
        self.trips[i] = Some(trip);
        motion
    }

    /// The palette: the debug colors, and the sprites' own, in each side's colors.
    pub fn palette(&self) -> Palette {
        let mut pal = Palette::debug();
        shadows::set_palette(&mut pal);
        self.colours.set(&mut pal, [colors::TEAM[1].1, colors::TEAM[0].1]);
        pal
    }

    /// The blue side's main color 1 (`part` 0) or 2 (1) goes on to the next skin, and after
    /// the last back to as drawn.
    pub fn cycle_skin(&mut self, part: usize) {
        self.skins[part] = match self.skins[part] {
            None => Some(0),
            Some(i) if i + 1 < colors::SKINS.len() => Some(i + 1),
            Some(_) => None,
        };
        (self.colours, self.tables, self.patch) = wear(&self.sprites, self.skins);
    }

    /// The camera at the start: the plateau in the middle of the view, the map's top
    /// at the top.
    pub fn start_camera(&self) -> Camera {
        let mut cam = Camera { x: 0, y: 0 };
        // The battle's patches are at the east end.
        let x = if self.battle.is_some() { 21 } else { 18 };
        cam.center_on(x * TILE_PX, VIEW_H / 2, &self.world.map);
        cam
    }

    /// The units with a sprite, on the ground or in the air.
    fn ids_of(&self, name: &str) -> Vec<u32> {
        self.world.units.iter().filter(|u| self.sprites.units[self.skin[u.kind]].name == name).map(|u| u.id).collect()
    }

    /// A unit's sprites.
    fn sprite(&self, i: usize) -> &UnitSprites {
        &self.sprites.units[self.skin[self.world.units[i].kind]]
    }

    /// Whether a unit could stand where it is: a flier, whether it can land there.
    fn ground_open(&self, i: usize) -> bool {
        let k = self.skin[self.world.units[i].kind];
        self.world.layers[self.world.kinds[k].layer].open_at(self.world.units[i].pos)
    }

    /// A flier on the ground takes off where it stands, cutting short what it was doing.
    fn take_off(&mut self, i: usize) {
        if self.looks[i].wing != Wing::Ground || !self.sprite(i).flies() || self.looks[i].dead.is_some() || self.trips[i].is_some() {
            return;
        }
        let id = self.world.units[i].id;
        self.world.order_stop(&[id]);
        let l = &mut self.looks[i];
        (l.wing, l.act, l.work, l.then) = (Wing::Rising(0), None, None, None);
    }

    /// A flier in the air lands where it is, if it could stand there, or flies to the nearest
    /// ground it could stand on and lands there.
    fn land(&mut self, i: usize) {
        if !self.looks[i].wing.up() || !self.sprite(i).walks() || self.looks[i].dead.is_some() {
            return;
        }
        let id = self.world.units[i].id;
        self.world.order_stop(&[id]);
        let l = &mut self.looks[i];
        (l.act, l.work, l.then) = (None, None, None);
        if self.ground_open(i) {
            self.looks[i].wing = Wing::Falling(0);
            return;
        }
        let k = self.skin[self.world.units[i].kind];
        let (tx, ty) = self.world.units[i].pos.tile();
        if let Some((gx, gy)) = self.world.layers[self.world.kinds[k].layer].nearest_open(tx, ty) {
            self.world.order_move(&[id], Pos::tile_center(gx, gy));
            self.looks[i].wing = Wing::Seeking;
        }
    }

    /// The fliers taking off finish it and go up, those landing come down, and those on their
    /// way to land do once they're there. A flier's sim kind changes as it leaves the ground
    /// and as it's back on it.
    fn wings(&mut self) {
        for i in 0..self.world.units.len() {
            if self.looks[i].dead.is_some() {
                continue;
            }
            let k = self.skin[self.world.units[i].kind];
            let n = self.sprites.units[k].land[self.looks[i].facing].len();
            let id = self.world.units[i].id;
            match self.looks[i].wing {
                Wing::Rising(t) if act_frame(t + 1) >= n => {
                    self.world.units[i].kind = self.air_kind[k].expect("a flier");
                    self.looks[i].wing = Wing::Up;
                    if let Some(to) = self.looks[i].then.take() {
                        self.world.order_move(&[id], to);
                    }
                }
                Wing::Falling(t) if act_frame(t + 1) >= n => {
                    self.world.units[i].kind = k;
                    let l = &mut self.looks[i];
                    (l.wing, l.still, l.phase) = (Wing::Ground, STAND_AFTER, 0.0);
                    if let Some(to) = self.looks[i].then.take() {
                        self.order(&[id], to);
                    }
                }
                Wing::Rising(t) => self.looks[i].wing = Wing::Rising(t + 1),
                Wing::Falling(t) => self.looks[i].wing = Wing::Falling(t + 1),
                Wing::Seeking if !self.world.units[i].is_moving() => {
                    self.looks[i].wing = if self.ground_open(i) { Wing::Falling(0) } else { Wing::Up };
                }
                _ => {}
            }
        }
    }

    /// The selected fliers take off, or land (`T`). Henry, on the take-off: "a very nice touch
    /// for when the player transforms their ground beetles to flying ones." In the battle, the
    /// player's word stands: the beetle doesn't take off or land on its own after it.
    pub fn fly_selected(&mut self) {
        for i in 0..self.world.units.len() {
            if !self.selected.contains(&self.world.units[i].id) || self.looks[i].dead.is_some() {
                continue;
            }
            match self.looks[i].wing {
                Wing::Ground => self.take_off(i),
                Wing::Up | Wing::Seeking => self.land(i),
                _ => continue,
            }
            if let Some(f) = self.fighters.get_mut(i) {
                f.flew = true;
                f.landed = true;
            }
        }
    }

    /// One tick: the script, the jumpers, the world, then how each unit looks.
    pub fn step(&mut self) {
        if self.scripted {
            for (g, (name, legs)) in LEGS.iter().enumerate() {
                let ids = self.ids_of(name);
                let idle = self.world.units.iter().enumerate().filter(|(_, u)| ids.contains(&u.id)).all(|(i, u)| {
                    let l = &self.looks[i];
                    !u.is_moving() && self.trips[i].is_none() && l.still >= STAND_AFTER && l.act.is_none() && matches!(l.wing, Wing::Ground | Wing::Up)
                });
                let (next, stood, fired, flown) = self.legs[g];
                self.legs[g] = (next, if idle { stood + 1 } else { 0 }, fired, flown);
                let fliers: Vec<usize> = (0..self.world.units.len()).filter(|&i| ids.contains(&self.world.units[i].id) && self.sprite(i).flies()).collect();
                // Units with an attack make it once at each stop, in the facing they
                // arrived in; fliers then take off, or land.
                if idle && !fired {
                    self.act(&ids, Act::Ranged);
                    self.legs[g].2 = true;
                } else if idle && !flown && !fliers.is_empty() {
                    for i in fliers {
                        if self.looks[i].wing == Wing::Ground { self.take_off(i) } else { self.land(i) }
                    }
                    self.legs[g].3 = true;
                } else if idle && stood + 1 >= LEG_PAUSE {
                    let (tx, ty) = legs[next % legs.len()];
                    self.order(&ids, Pos::tile_center(tx, ty));
                    self.legs[g] = (next + 1, 0, false, false);
                }
            }
        }
        self.showcase_step();
        self.battle_step();
        // Where each unit's crystal shot would land, if it has a target.
        let aims: Vec<Option<(f32, f32)>> = (0..self.world.units.len()).map(|i| self.aim(i)).collect();
        let motions: Vec<Motion> = (0..self.world.units.len()).map(|i| if self.circuits[i].is_some() { self.walk_circuit(i) } else { self.drive(i) }).collect();
        self.world.step();
        let mut fired = Vec::new();
        for (i, ((u, l), motion)) in self.world.units.iter().zip(self.looks.iter_mut()).zip(motions).enumerate() {
            let sprite = self.skin[u.kind];
            let s = &self.sprites.units[sprite];
            let p = px(u.pos);
            let d = (p.0 - l.last.0, p.1 - l.last.1);
            l.last = p;
            l.beat = l.beat.wrapping_add(1);
            if let Some(t) = l.dead {
                l.dead = Some(t.saturating_add(1));
                continue;
            }
            l.vel = (0.5 * l.vel.0 + 0.5 * d.0, 0.5 * l.vel.1 + 0.5 * d.1);
            let speed = s.speed / TICKS_PER_SECOND as f32;
            let moved = d.0.hypot(d.1);
            l.air = None;
            let walking = match motion {
                Motion::Air(f, facing) => {
                    // It jumps straight across: north, south, east or west.
                    (l.air, l.facing, l.want, l.still) = (Some(f), facing, facing, 0);
                    continue;
                }
                Motion::Walked => moved > 0.01,
                // Being pushed while standing isn't walking.
                Motion::Sim => u.is_moving() && moved > 0.25 * speed,
            };
            if walking {
                l.still = 0;
                // A move cuts an attack short, and ends work.
                (l.act, l.work) = (None, None);
                if l.vel.0.hypot(l.vel.1) > 0.3 * speed {
                    l.want = facing_toward(l.vel, l.want);
                }
            } else {
                l.still = l.still.saturating_add(1);
            }
            l.facing = turn_one(l.facing, l.want);
            if let Some((a, t)) = l.act {
                let air = l.wing.up();
                let now = a.frame(s, air, t);
                let next = a.frame(s, air, t + 1);
                l.act = (next < a.frames(s, air)[l.facing].len()).then_some((a, t + 1));
                // In the sandbox show every origin in the volley. The scripted battle
                // accounts for one damaging projectile per attack.
                let places = if air { &s.air_places[l.facing] } else { &s.places[l.facing] };
                let shots = if self.battle.is_some() { &places[..places.len().min(1)] } else { &places[..] };
                for la in shots {
                    let launch = if la.frame == 0 { t == 0 } else { now < la.frame && next >= la.frame };
                    if a != Act::Ranged || s.shot.is_empty() || !launch {
                        continue;
                    }
                    let ahead = l.facing as f32 * TAU / 8.0;
                    let from = (p.0 + la.dx, p.1 + la.dy);
                    let origin = if shots.len() > 1 { p } else { from };
                    let target = (origin.0 + SHOT_RANGE * ahead.sin(), origin.1 + SHOT_RANGE * ahead.cos());
                    let to = aims[i].unwrap_or(target);
                    let damage = if self.battle.is_some() { SHOT_DAMAGE } else { 0 };
                    let shot = Shot { sprite, owner: u.owner, damage, ticks: SHOT_TICKS, apex: SHOT_APEX, from, to, lift: la.lift, t: 0, strike: None };
                    fired.push(match s.straight {
                        Some((speed, _, h)) => Shot { ticks: ((dist(from, to) / speed).round() as u32).max(1), apex: 0.0, strike: Some(h), ..shot },
                        None if aims[i].is_some() => {
                            let (ticks, apex) = shot_flight(dist(from, to));
                            Shot { ticks, apex, ..shot }
                        }
                        None => shot,
                    });
                }
            }
            if let Some(t) = l.work {
                // In the showcase the dig loops a set number of times.
                let done = self.showcase.is_some() && work_index(s, l.wing.up(), t + 1)
                    >= SHOWCASE_WORK_LOOPS * work_frames(s, l.wing.up())[l.facing].len();
                l.work = (!done).then(|| t.wrapping_add(1));
            }
            if l.still == 0 && !l.wing.off() {
                l.phase += moved / l.stride[l.facing];
            } else if l.still >= STAND_AFTER {
                l.phase = 0.0;
            }
        }
        self.wings();
        // Impacts play once; projectiles land in theirs.
        for h in &mut self.hits {
            h.t += 1;
        }
        let units = &self.sprites.units;
        self.hits.retain(|h| hit_frame(&units[h.sprite], h.t) < units[h.sprite].hit.len());
        let mut landed = Vec::new();
        for shot in &mut self.shots {
            shot.t += 1;
            if shot.t >= shot.ticks {
                self.hits.push(Hit { sprite: shot.sprite, flame: shot.flame(&self.sprites, &self.tables), at: shot.to, t: 0 });
                landed.push(*shot);
            }
        }
        self.shots.retain(|shot| shot.t < shot.ticks);
        self.shots.extend(fired);
        // A crystal hurts the other side's units it lands on, or beside.
        for shot in landed.iter().filter(|s| s.damage > 0) {
            for i in 0..self.world.units.len() {
                let u = &self.world.units[i];
                let edge = dist(px(u.pos), shot.to) - (self.world.kinds[u.kind].radius / SUB) as f32;
                if u.owner != shot.owner && edge <= SPLASH_REACH {
                    self.hurt(i, shot.damage);
                }
            }
        }
        if let Some((_, _, t)) = &mut self.flash {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.flash = None;
            }
        }
    }

    /// The frame a unit shows now.
    fn frame(&self, i: usize) -> &Frame {
        let l = &self.looks[i];
        let s = self.sprite(i);
        let f = l.facing;
        // A flier dies as it is, on the ground or off it.
        let death = if l.wing.off() && !s.air_death[f].is_empty() { &s.air_death[f] } else { &s.death[f] };
        let land = &s.land[f];
        if let Some(t) = l.dead.filter(|_| !death.is_empty()) {
            &death[act_frame(t).min(death.len() - 1)]
        } else if let Some(j) = l.air {
            &s.jump[f][j]
        } else if let Wing::Rising(t) = l.wing {
            &land[land.len() - 1 - act_frame(t).min(land.len() - 1)]
        } else if let Wing::Falling(t) = l.wing {
            &land[act_frame(t).min(land.len() - 1)]
        } else if let Some((a, t)) = l.act {
            let clip = &a.frames(s, l.wing.up())[f];
            &clip[a.frame(s, l.wing.up(), t).min(clip.len() - 1)]
        } else if let Some(t) = l.work.filter(|_| !work_frames(s, l.wing.up())[f].is_empty()) {
            let w = &work_frames(s, l.wing.up())[f];
            &w[work_index(s, l.wing.up(), t) % w.len()]
        } else if l.wing.up() {
            &s.fly[f][act_frame(l.beat) % s.fly[f].len()]
        } else if l.still >= STAND_AFTER {
            &s.stand[l.facing]
        } else {
            let walk = &s.walk[l.facing];
            &walk[l.phase as usize % walk.len()]
        }
    }

    /// A unit's frame's rectangle on the world: left, top, width, height.
    fn frame_rect(&self, i: usize) -> (i32, i32, i32, i32) {
        let f = self.frame(i);
        let (x, y) = px(self.world.units[i].pos);
        ((x - f.ax).round() as i32, (y - f.ay).round() as i32, f.w as i32, f.h as i32)
    }

    /// Selects the unit drawn at a world pixel, the frontmost if several; or nothing.
    pub fn click(&mut self, wx: i32, wy: i32) {
        let hit = self.unit_at(wx, wy);
        self.selected = hit.map(|i| vec![self.world.units[i].id]).unwrap_or_default();
    }

    /// The living unit drawn at a world pixel, the frontmost if several.
    fn unit_at(&self, wx: i32, wy: i32) -> Option<usize> {
        (0..self.world.units.len())
            .filter(|&i| {
                let (l, t, w, h) = self.frame_rect(i);
                let f = self.frame(i);
                self.looks[i].dead.is_none() && (l..l + w).contains(&wx) && (t..t + h).contains(&wy) && self.sprites.pixel(f, (wx - l) as usize, (wy - t) as usize) != 0
            })
            .max_by_key(|&i| (self.world.units[i].pos.y, self.world.units[i].id))
    }

    /// Selects every unit whose footprint touches a box of world pixels: in the battle, the
    /// living ones on the blue side.
    pub fn select_box(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (l, r, t, b) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
        let battle = self.battle.is_some();
        self.selected = self
            .world
            .units
            .iter()
            .zip(&self.looks)
            .filter(|(u, look)| !battle || (u.owner == BLUE && look.dead.is_none()))
            .map(|(u, _)| u)
            .filter(|u| {
                let (x, y) = (u.pos.x / SUB, u.pos.y / SUB);
                let rad = self.world.kinds[u.kind].radius / SUB;
                x + rad >= l && x - rad <= r && y + rad >= t && y - rad <= b
            })
            .map(|u| u.id)
            .collect();
    }

    /// The selected units that have a ranged attack stop and make it once, in place, facing
    /// the way they face (`F`): the Megabeast's crystal shot, which lobs a crystal from its
    /// back to a spot ahead, or at its target in the battle (`Shot`), and the Dinosaur's bolt. Henry: "I need to see them in
    /// game to but sure … let's just put them in".
    pub fn fire_selected(&mut self) {
        let ids = self.selected.clone();
        self.act(&ids, Act::Ranged);
    }

    /// The selected units that have a melee attack stop and make it once, in place, facing
    /// the way they face (`D`): the Megabeast gores with its tusks (facing north, it
    /// lunges), and the scout thrusts its spear. Henry: "put it in the demo and make a backlog item to
    /// make it more vicious".
    pub fn gore_selected(&mut self) {
        let ids = self.selected.clone();
        self.act(&ids, Act::Melee);
    }

    /// The selected units that have a special stop and make it once, in place, facing the
    /// way they face (`S`). The Megabeast's crest flares (Henry: "Into the demo"); the
    /// beetles glow, on the ground and in the air.
    pub fn special_selected(&mut self) {
        let ids = self.selected.clone();
        self.act(&ids, Act::Special);
    }

    /// These units, those that have this act, stop and make it once, in place.
    fn act(&mut self, ids: &[u32], act: Act) {
        for i in 0..self.world.units.len() {
            let (id, l) = (self.world.units[i].id, &self.looks[i]);
            if !ids.contains(&id) || self.trips[i].is_some() || l.dead.is_some() || l.wing.turning() || act.frames(self.sprite(i), l.wing.up())[l.facing].is_empty() {
                continue;
            }
            self.world.order_stop(&[id]);
            (self.looks[i].act, self.looks[i].work) = (Some((act, 0)), None);
        }
    }

    /// The selected units that can work start working in place, facing the way they
    /// face, and loop until they move; those already working stop (`G`): the Megabeast
    /// digs with its tusks (facing north, it lunges), and the scout gathers. Henry:
    /// "alright put a backlog item to fix those grey pixels in the east facing and put
    /// it in". A flier works in the air if it has work there (the 1x1 beetle pokes its
    /// stick down; Henry: "It passes"), hovering in place; not while it takes off or lands.
    pub fn work_selected(&mut self) {
        for i in 0..self.world.units.len() {
            let id = self.world.units[i].id;
            let (wing, facing) = (self.looks[i].wing, self.looks[i].facing);
            if !self.selected.contains(&id) || self.trips[i].is_some() || self.looks[i].dead.is_some() || (wing.off() && !wing.up()) || work_frames(self.sprite(i), wing.up())[facing].is_empty() {
                continue;
            }
            let l = &mut self.looks[i];
            if l.work.is_some() {
                l.work = None;
            } else {
                self.world.order_stop(&[id]);
                (l.act, l.work) = (None, Some(0));
            }
        }
    }

    /// Sends the selected units to a world pixel.
    pub fn command(&mut self, wx: i32, wy: i32) {
        // In the walks scene the units keep to their circuits.
        if self.selected.is_empty() || !self.labels.is_empty() {
            return;
        }
        if self.battle.is_some() {
            self.battle_command(wx, wy);
            return;
        }
        let ids = self.selected.clone();
        self.order(&ids, Pos::new(wx * SUB + SUB / 2, wy * SUB + SUB / 2));
        self.flash = Some((wx, wy, TICKS_PER_SECOND / 2));
    }

    /// Draws the whole frame.
    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera) {
        draw_frame_with(fb, &self.world, None, cam, None, |fb| {
            let map = &self.world.map;
            draw_cliffs(fb, map, cam);
            // The battle's matter patches stand on low ground: the outcrop is drawn over it.
            for (tx, ty, sx, sy) in visible(map, cam) {
                if map.tile(tx as usize, ty as usize) == Tile::Matter {
                    rect(fb, sx, sy, TILE_PX, TILE_PX, if (tx + ty) % 2 == 1 { palette::LOW_ALT } else { palette::LOW });
                }
            }
            draw_pebbles(fb, map, cam);
            draw_edges(fb, map, cam);
            self.draw_units(fb, cam);
            for (x, y, label) in &self.labels {
                let (sx, sy) = (x - cam.x, y - cam.y);
                if (0..VIEW_H - 8).contains(&sy) {
                    text_shadowed(fb, sx, sy, label, palette::WHITE, palette::ROCK_LIP);
                }
            }
        });
        self.draw_help(fb);
    }

    fn shadow_pose(&self, i: usize) -> shadows::Pose<'_> {
        let l = &self.looks[i];
        let u = &self.world.units[i];
        let motion = match l.wing {
            Wing::Ground => shadows::Motion::Ground,
            Wing::Rising(_) | Wing::Falling(_) => shadows::Motion::Landing,
            _ => shadows::Motion::Flying,
        };
        // A jumper's position already includes its arc. Use its elevation along that
        // arc instead of looking up the tile underneath its raised feet.
        let jump_height = match &self.trips[i] {
            Some(Trip { phase: Phase::Jump(path, k), .. }) => {
                let timing = self.timings[self.skin[u.kind]][path.facing].as_ref().unwrap();
                let t = timing.air_share(k.saturating_sub(1) as f32 / TICKS_PER_SECOND as f32);
                let end = if path.up { 1.0 } else { -1.0 };
                let z = jumps::arc(end, path.apex / path.height.1.abs(), t);
                let h = if path.up { z } else { 1.0 + z };
                Some((shadows::RISE as f32 * h).round() as i32)
            }
            _ => None,
        };
        shadows::Pose {
            sprite: self.sprite(i), facing: l.facing, frame: self.frame(i), at: px(u.pos), motion, jump_height,
            ticks_left: l.dead.map(|age| (BODY_LIES - age) as u64),
        }
    }

    fn draw_units(&self, fb: &mut Framebuffer, cam: Camera) {
        let units = &self.world.units;
        // Bodies lie under the living, and are gone after a while.
        let shown = |i: usize| self.looks[i].dead.is_none_or(|t| t < BODY_LIES);
        let mut order: Vec<usize> = (0..units.len()).filter(|&i| shown(i)).collect();
        order.sort_by_key(|&i| (self.looks[i].dead.is_none(), units[i].pos.y, units[i].id));
        let poses = order.iter().map(|&i| self.shadow_pose(i));
        self.shadows.draw(fb, &self.sprites, &self.world.map, cam, poses);
        for &i in &order {
            if self.selected.contains(&units[i].id) {
                let radius = self.world.kinds[units[i].kind].radius / SUB;
                let (rx, ry) = ring(self.sprite(i), radius, self.looks[i].wing.off());
                ellipse(fb, units[i].pos.x / SUB - cam.x, units[i].pos.y / SUB - ry + RING_BELOW - cam.y, rx, ry);
            }
        }
        for shot in &self.shots {
            let ((x, y), _) = shot.place();
            // A shot a few px across (the 1x1 beetle's stone) has a line as wide as itself, as its
            // preview had it (stone_beetle1.py): an ellipse this size showed more than the stone.
            let w = self.sprites.units[shot.sprite].shot.first().map_or(0, |f| f.w as i32);
            let (rx, ry) = if w <= 4 { (w / 2, 0) } else { (5, 2) };
            shadow(fb, x.round() as i32 - cam.x, y.round() as i32 - cam.y, rx, ry);
        }
        // The living and the matter patches, back to front; a patch's outcrop stands on its
        // tile's bottom edge.
        let patch = self.sprites.prop("patch");
        let patches: Vec<(i32, i32)> = self.battle.as_ref().map(|b| b.patches.clone()).unwrap_or_default();
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        enum Drawn {
            Unit(usize),
            Patch(i32, i32),
        }
        // The dead under the rest, and fliers over them, as long as they're off the ground.
        let depth = |i: usize| match (self.looks[i].wing.off(), self.looks[i].dead.is_some()) {
            (true, _) => (1 << 20) + units[i].pos.y / SUB,
            (false, true) => i32::MIN,
            (false, false) => units[i].pos.y / SUB,
        };
        let mut back_to_front: Vec<(i32, Drawn)> = order.iter().map(|&i| (depth(i), Drawn::Unit(i))).collect();
        back_to_front.extend(patches.iter().map(|&(tx, ty)| ((ty + 1) * TILE_PX - 8, Drawn::Patch(tx, ty))));
        back_to_front.sort();
        for (_, d) in back_to_front {
            match (d, patch) {
                (Drawn::Unit(i), _) => {
                    let (l, t, _, _) = self.frame_rect(i);
                    let at = (l - cam.x, t - cam.y);
                    let side = (units[i].owner == RED) as usize;
                    let table = &self.tables[self.skin[units[i].kind]][side];
                    if let Some(age) = self.looks[i].dead && let Some(keep) = body_fade((BODY_LIES - age) as u64) {
                        self.sprites.draw_where(fb, self.frame(i), at, VIEW_H, table, keep);
                    } else {
                        let f = self.frame(i);
                        if self.looks[i].work.is_some() && let Some(tool) = self.sprites.work_tools.get(&(f.x, f.y)) {
                            // The sandbox work command has no job. Aim just ahead of the worker.
                            let worker = (at.0 + f.ax as i32, at.1 + f.ay as i32);
                            let sites = [(6,14), (23,10), (30,0), (29,-10), (14,-14), (-29,-10), (-30,0), (-23,10)];
                            let (dx, dy) = sites[self.looks[i].facing];
                            let target = (worker.0 + dx, worker.1 + dy);
                            tool.draw_link(fb, worker, target, table);
                            let t = &tool.frame;
                            self.sprites.draw(fb, t, (target.0 - t.ax as i32, target.1 - t.ay as i32), VIEW_H, table);
                        }
                        self.sprites.draw(fb, f, at, VIEW_H, table);
                    }
                }
                (Drawn::Patch(tx, ty), Some(f)) => {
                    let (x, y) = (tx * TILE_PX + TILE_PX / 2, (ty + 1) * TILE_PX);
                    self.sprites.draw(fb, f, ((x as f32 - f.ax).round() as i32 - cam.x, (y as f32 - f.ay).round() as i32 - cam.y), VIEW_H, &self.patch);
                }
                (Drawn::Patch(..), None) => {}
            }
        }
        // Health, over the hurt and the selected.
        for (i, f) in self.fighters.iter().enumerate() {
            if self.looks[i].dead.is_some() || (f.hp >= f.max && !self.selected.contains(&units[i].id)) {
                continue;
            }
            let s = self.sprite(i);
            let fc = self.looks[i].facing;
            let top = if self.looks[i].wing.off() { s.fly[fc][0].ay } else { s.stand[fc].ay };
            let (rx, _) = ring(s, self.world.kinds[units[i].kind].radius / SUB, self.looks[i].wing.off());
            let (w, x) = (2 * rx, units[i].pos.x / SUB - rx - cam.x);
            let y = units[i].pos.y / SUB - top.round() as i32 - 5 - cam.y;
            if (0..VIEW_H - 3).contains(&y) {
                let full = (w * f.hp.max(0) / f.max.max(1)).max(1);
                rect(fb, x - 1, y - 1, w + 2, 4, palette::BAR_BACK);
                let c = if f.hp * 3 > f.max * 2 { palette::BAR_WORK } else if f.hp * 3 > f.max { palette::BAR_BUILD } else { palette::UNIT_1 };
                rect(fb, x, y, full, 2, c);
            }
        }
        for h in &self.hits {
            let s = &self.sprites.units[h.sprite];
            if let (Some(flame), Some((_, _, height))) = (h.flame, s.straight) {
                flame.tail(fb, cam, (h.at.0, h.at.1 - height), h.t, 0.0..=1.0);
            }
            let f = &s.hit[hit_frame(s, h.t).min(s.hit.len() - 1)];
            self.sprites.draw(fb, f, ((h.at.0 - f.ax).round() as i32 - cam.x, (h.at.1 - f.ay).round() as i32 - cam.y), VIEW_H, &self.tables[h.sprite][0]);
        }
        for shot in &self.shots {
            let s = &self.sprites.units[shot.sprite];
            if let (Some(flame), Some(height)) = (shot.flame(&self.sprites, &self.tables), shot.strike) {
                flame.draw(fb, cam, (shot.to.0, shot.to.1 - height), shot.t, 0.0..=1.0);
                continue;
            }
            let ((x, y), lift) = shot.place();
            let f = &s.shot[shot.frame(s.shot.len())];
            self.sprites.draw(fb, f, ((x - f.ax).round() as i32 - cam.x, (y - lift - f.ay).round() as i32 - cam.y), VIEW_H, &self.tables[shot.sprite][0]);
        }
        if let Some((x, y, ticks)) = self.flash {
            let r = 2 + ticks as i32 / 2;
            ellipse(fb, x - cam.x, y - cam.y, r, r / 2 + 1);
        }
    }

    /// How to play, and what's selected, in the panel beside the minimap.
    fn draw_help(&self, fb: &mut Framebuffer) {
        let x = MINIMAP_X + minimap_size(&self.world.map).0 + 16;
        let y = MINIMAP_Y;
        if !self.labels.is_empty() {
            text(fb, x, y, "WALKS: EACH UNIT WALKS AN OCTAGON, ONE SIDE PER FACING, CLOCKWISE FROM EAST.", palette::WHITE);
            text(fb, x, y + 14, "SCROLL DOWN PAST THE BEETLES FOR THE GROUND DINOSAURS. SAUROPODS ARE LAST.", palette::TEXT_DIM);
            text(fb, x, y + 26, "LEFT: A FRAME PER STRIDE MEASURED IN EACH FACING, AS THE DEMO FIRST PLAYED.", palette::TEXT_DIM);
            text(fb, x, y + 38, "MIDDLE: ONE PACE FROM THE SIDE-ON STRIDE, AS IT PLAYS NOW. RIGHT: FROM THE AVERAGE.", palette::TEXT_DIM);
            text(fb, x, y + 50, &format!("ARROW KEYS OR SCREEN EDGES: SCROLL.  {FULLSCREEN_KEYS}: WINDOW.  ESC: QUIT."), palette::TEXT_DIM);
            return;
        }
        if let Some(b) = &self.battle {
            if b.hero == "pair" {
                text(fb, x, y, "SPRITE DEMO: THE MEGABEAST AND THE 2X2 BEETLE SIDE BY SIDE; FROGS COME IN WAVES.", palette::WHITE);
            } else if b.hero == "beetle2" {
                text(fb, x, y, "SPRITE DEMO: THE 2X2 BEETLE AND ITS SCOUTS MINE; THE RED SIDE COMES FOR THEM.", palette::WHITE);
            } else if b.hero == "beetle1" {
                text(fb, x, y, "SPRITE DEMO: THE 1X1 BEETLE AND ITS SCOUTS MINE; THE RED SIDE COMES FOR THEM.", palette::WHITE);
            } else {
                text(fb, x, y, "SPRITE DEMO: THE MEGABEAST AND ITS SCOUTS MINE; THE RED SIDE COMES FOR THEM.", palette::WHITE);
            }
            text(fb, x, y + 14, "LEFT-CLICK OR DRAG: SELECT.  RIGHT-CLICK: MOVE, ATTACK A RED UNIT, OR MINE A PATCH.", palette::TEXT_DIM);
            text(fb, x, y + 26, &format!("ARROW KEYS OR SCREEN EDGES: SCROLL.  {FULLSCREEN_KEYS}: WINDOW.  ESC: QUIT."), palette::TEXT_DIM);
            if b.hero == "pair" {
                text(fb, x, y + 38, "AT 10 SECONDS THE BEETLE TAKES OFF, FLIES BACK A LITTLE AND FIGHTS FROM THE AIR;", palette::TEXT_DIM);
                text(fb, x, y + 50, "AT 20 IT LANDS.  T: TAKE OFF OR LAND.  WHEN EITHER SIDE IS GONE, EVERYONE COMES BACK.", palette::TEXT_DIM);
                text(fb, x, y + 76, "TAB: SWITCH TO THE MEGABEAST", palette::WHITE);
            } else if b.hero == "beetle2" {
                text(fb, x, y + 38, "THE BEETLE'S HORN GLOWS AT THE FIRST SIGHT OF THEM; IT FLIES UP AND FIRES ITS HORN.", palette::TEXT_DIM);
                text(fb, x, y + 50, "EVERY OTHER ROUND IT COMES DOWN, HURT, AND FIGHTS ON THE GROUND.  T: TAKE OFF OR LAND.", palette::TEXT_DIM);
                text(fb, x, y + 62, "F, D, S: FIRE, JAB, GLOW.  WHEN EITHER SIDE IS GONE, EVERYONE COMES BACK.", palette::TEXT_DIM);
                text(fb, x, y + 76, "TAB: SWITCH TO THE 1X1 BEETLE", palette::WHITE);
            } else if b.hero == "beetle1" {
                text(fb, x, y + 38, "ITS ANTENNAE AND STICK GLOW AT THE FIRST SIGHT OF THEM; IT FLIES UP AND SLINGS STONES.", palette::TEXT_DIM);
                text(fb, x, y + 50, "EVERY OTHER ROUND IT COMES DOWN, HURT, AND FIGHTS ON THE GROUND.  T: TAKE OFF OR LAND.", palette::TEXT_DIM);
                text(fb, x, y + 62, "F, D, S, G: SLING, HIT, GLOW, SCOOP.  WHEN EITHER SIDE IS GONE, EVERYONE COMES BACK.", palette::TEXT_DIM);
                text(fb, x, y + 76, "TAB: SWITCH TO THE MEGABEAST AND THE 2X2 BEETLE TOGETHER", palette::WHITE);
            } else {
                text(fb, x, y + 38, "THE MEGABEAST FLARES ITS CREST AT THE FIRST SIGHT OF THEM, LOBS CRYSTALS, AND GORES.", palette::TEXT_DIM);
                text(fb, x, y + 50, "WHEN EITHER SIDE IS GONE, EVERYONE COMES BACK.  F, D, S, G: FIRE, GORE, FLARE, WORK.", palette::TEXT_DIM);
                text(fb, x, y + 76, "TAB: SWITCH TO THE 2X2 BEETLE", palette::WHITE);
            }
            self.draw_selected(fb, x, y + 90);
            return;
        }
        text(fb, x, y, "MOVEMENT DEMO: THE SPRITE TEST'S UNITS", palette::WHITE);
        text(fb, x, y + 14, "LEFT-CLICK OR DRAG: SELECT.  RIGHT-CLICK: MOVE.", palette::TEXT_DIM);
        text(fb, x, y + 26, &format!("ARROW KEYS OR SCREEN EDGES: SCROLL.  {FULLSCREEN_KEYS}: WINDOW.  ESC: QUIT."), palette::TEXT_DIM);
        text(fb, x, y + 38, "SCOUTS, DINOSAURS AND THE MEGABEAST JUMP CLIFFS.", palette::TEXT_DIM);
        text(fb, x, y + 50, "THE MEGABEAST: F FIRES ITS CRYSTAL SHOT.  D GORES WITH ITS TUSKS (MELEE).", palette::TEXT_DIM);
        text(fb, x, y + 62, "S FLARES ITS CREST (ITS SPECIAL).  G WORKS (DIGS) UNTIL MOVED, OR G AGAIN.", palette::TEXT_DIM);
        text(fb, x, y + 74, "THE 2X2 BEETLE: T TAKES OFF OR LANDS.  F FIRES ITS HORN, D JABS, S GLOWS.", palette::TEXT_DIM);
        text(fb, x, y + 86, "THE 1X1 BEETLE: T TAKES OFF OR LANDS.  F SLINGS A STONE, D HITS, S GLOWS, G SCOOPS.", palette::TEXT_DIM);
        self.draw_selected(fb, x, y + 104);
    }

    /// What's selected, as icons at the panel's right, one per kind and side, each with how
    /// many; and under them, the blue side's colors.
    fn draw_icons(&self, fb: &mut Framebuffer) {
        let mut groups: Vec<(usize, bool, u8, usize)> = Vec::new();
        for i in (0..self.world.units.len()).filter(|&i| self.selected.contains(&self.world.units[i].id)) {
            let k = self.world.units[i].kind;
            let (s, air, side) = (self.skin[k], self.air_kind[self.skin[k]] == Some(k), self.world.units[i].owner);
            match groups.iter_mut().find(|g| (g.0, g.1, g.2) == (s, air, side)) {
                Some(g) => g.3 += 1,
                None => groups.push((s, air, side, 1)),
            }
        }
        let right = VIEW_W - 8;
        for (n, &(s, air, side, count)) in groups.iter().take(ICONS_SHOWN).enumerate() {
            let (x, y) = (right - (ICONS_SHOWN - n) as i32 * (ICON_BOX + 4) + 4, MINIMAP_Y);
            fb.fill_rect(x, y, ICON_BOX, ICON_BOX, palette::PANEL_DARK);
            fb.rect_outline(x, y, ICON_BOX, ICON_BOX, palette::TEXT_DIM);
            match self.sprites.icon(&self.sprites.units[s].name, air) {
                Some(f) => self.sprites.draw(fb, f, (x + (ICON_BOX - f.w as i32) / 2, y + (ICON_BOX - f.h as i32) / 2), FB_H as i32, &self.tables[s][(side == RED) as usize]),
                None => {
                    let name = shown_name(&self.sprites.units[s].name).to_uppercase();
                    text(fb, x + 3, y + 3, &name, palette::TEXT_DIM);
                }
            }
            if count > 1 {
                let c = format!("X{count}");
                text_shadowed(fb, x + ICON_BOX - 3 - text_width(&c), y + ICON_BOX - 10, &c, palette::WHITE, palette::BLACK);
            }
        }
        let name = |s: Option<usize>| s.map_or("AS DRAWN".to_string(), |i| colors::SKINS[i].0.to_uppercase());
        let line = format!("C, X: COLOR 1 {}, COLOR 2 {}", name(self.skins[0]), name(self.skins[1]));
        text(fb, right - text_width(&line), MINIMAP_Y + ICON_BOX + 8, &line, palette::TEXT_DIM);
    }

    /// What's selected, as a line of text.
    fn draw_selected(&self, fb: &mut Framebuffer, x: i32, y: i32) {
        self.draw_icons(fb);
        let mut counts: Vec<(String, usize)> = Vec::new();
        for u in self.world.units.iter().filter(|u| self.selected.contains(&u.id)) {
            let name = self.world.kinds[u.kind].name.to_uppercase();
            match counts.iter_mut().find(|(n, _)| *n == name) {
                Some((_, c)) => *c += 1,
                None => counts.push((name, 1)),
            }
        }
        let sel = if counts.is_empty() {
            "SELECTED: NOTHING".to_string()
        } else {
            let parts: Vec<String> = counts.iter().map(|(n, c)| format!("{c} {n}")).collect();
            format!("SELECTED: {}", parts.join(", "))
        };
        text(fb, x, y, &sel, palette::WHITE);
    }
}

/// What the demo calls a sprite, for what's selected.
fn shown_name(sprite: &str) -> &str {
    match sprite {
        "giraffe_beetle" => "Giraffe beetle",
        "cube_worker" => "Cube worker",
        "oct_skirmisher" => "Octahedron skirmisher",
        "ico_mage" => "Icosahedron mage",
        "dod_guard" => "Dodecahedron guard",
        "tetra_rider" => "Tetrahedron rider",
        "beetle2" => "2x2 beetle",
        "beetle1" => "1x1 beetle",
        other => other,
    }
}

/// The selection panel's icon boxes: how big, and how many show.
const ICON_BOX: i32 = 52;
const ICONS_SHOWN: usize = 5;

/// How far below a selected unit's feet its ring reaches, in pixels.
const RING_BELOW: i32 = 3;

/// A selected unit's ring: as wide as 0.8 of its standing picture, averaged over the
/// eight facings, and no narrower than its footprint; half as tall, around its feet
/// rather than centred on them. Henry, on rings the footprint's size centred on the
/// feet: "the selection circles are a bit low and a bit small, especially for the mega
/// beast".
fn ring(s: &UnitSprites, radius: i32, air: bool) -> (i32, i32) {
    let width = s.stand.iter().map(|f| f.w as f32).sum::<f32>() / 8.0;
    s.selection_ring(width, radius, air)
}

/// A filled ellipse in the shadow color, clipped to the map view: a projectile's shadow.
fn shadow(fb: &mut Framebuffer, cx: i32, cy: i32, rx: i32, ry: i32) {
    for dy in -ry..=ry {
        let y = cy + dy;
        if !(0..VIEW_H).contains(&y) {
            continue;
        }
        let half = (rx as f32 * (1.0 - (dy as f32 / (ry as f32 + 0.5)).powi(2)).max(0.0).sqrt()).round() as i32;
        let (x0, x1) = ((cx - half).max(0), (cx + half).min(VIEW_W - 1));
        if x0 <= x1 {
            fb.fill_rect(x0, y, x1 - x0 + 1, 1, palette::SHADOW);
        }
    }
}

/// An ellipse's outline in the selection color, clipped to the map view.
fn ellipse(fb: &mut Framebuffer, cx: i32, cy: i32, rx: i32, ry: i32) {
    let steps = 8 * rx.max(ry).max(1);
    for k in 0..steps {
        let t = k as f32 / steps as f32 * TAU;
        let (x, y) = (cx + (rx as f32 * t.cos()).round() as i32, cy + (ry as f32 * t.sin()).round() as i32);
        if (0..VIEW_H).contains(&y) && (0..VIEW_W).contains(&x) {
            fb.set(x, y, palette::SELECT);
        }
    }
}

/// The tiles in view: (tile x, tile y, screen x, screen y).
fn visible(map: &Map, cam: Camera) -> impl Iterator<Item = (i32, i32, i32, i32)> {
    let tx0 = (cam.x / TILE_PX).max(0);
    let ty0 = (cam.y / TILE_PX).max(0);
    let tx1 = ((cam.x + VIEW_W) / TILE_PX + 1).min(map.width() as i32);
    let ty1 = ((cam.y + VIEW_H) / TILE_PX + 1).min(map.height() as i32);
    (ty0..ty1).flat_map(move |ty| (tx0..tx1).map(move |tx| (tx, ty, tx * TILE_PX - cam.x, ty * TILE_PX - cam.y)))
}

/// A rectangle clipped to the map view.
fn rect(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, c: palette::Index) {
    let h = h.min(VIEW_H - y);
    if h > 0 {
        fb.fill_rect(x, y, w, h, c);
    }
}

/// Cliff tiles as the sprite test drew them (`art-tests/nano-banana-sprites/check.py`):
/// a rock face hatched up and down, with a dark lip, facing south; hatched sloping
/// down toward the low side facing east or west; and facing north, no face, only the
/// plateau's shadow on the low ground.
fn draw_cliffs(fb: &mut Framebuffer, map: &Map, cam: Camera) {
    let t = TILE_PX;
    for (tx, ty, sx, sy) in visible(map, cam) {
        if map.tile(tx as usize, ty as usize) != Tile::Cliff {
            continue;
        }
        let face = jumps::face(map, tx, ty);
        if face == Some(Face::North) {
            rect(fb, sx, sy, t, t, if (tx + ty) % 2 == 1 { palette::SHADE_ALT } else { palette::SHADE });
            continue;
        }
        rect(fb, sx, sy, t, t, palette::ROCK);
        match face {
            Some(Face::East) | Some(Face::West) => {
                let east = face == Some(Face::East);
                for yy in 0..t.min(VIEW_H - sy) {
                    for xx in 0..t {
                        if (if east { xx - yy } else { xx + yy }).rem_euclid(6) == 0 {
                            fb.set(sx + xx, sy + yy, palette::ROCK_HATCH);
                        }
                    }
                }
                rect(fb, if east { sx } else { sx + t - 2 }, sy, 2, t, palette::ROCK_LIP);
            }
            _ => {
                for xx in (0..t).step_by(5) {
                    rect(fb, sx + xx, sy, 1, t, palette::ROCK_HATCH);
                }
                if face == Some(Face::South) {
                    rect(fb, sx, sy, t, 2, palette::ROCK_LIP);
                }
            }
        }
    }
}

/// What goes over the ground beside a cliff: a north-facing plateau's rocky rim and
/// dark edge, and the shadow on the low ground beside an east or west face.
fn draw_edges(fb: &mut Framebuffer, map: &Map, cam: Camera) {
    let t = TILE_PX;
    for (tx, ty, sx, sy) in visible(map, cam) {
        match jumps::face(map, tx, ty) {
            Some(Face::North) => {
                let yb = sy + t;
                rect(fb, sx, yb, t, 4, palette::ROCK);
                for xx in (0..t).step_by(5) {
                    rect(fb, sx + xx, yb, 1, 4, palette::ROCK_HATCH);
                }
                rect(fb, sx, yb - 1, t, 2, palette::ROCK_LIP);
            }
            Some(Face::East) => rect(fb, sx + t, sy, 4, t, palette::SHADE),
            Some(Face::West) => rect(fb, sx - 4, sy, 4, t, palette::SHADE),
            _ => {}
        }
    }
}

/// A few pebbles on each tile of ground, the same every frame, so a foot that
/// slides shows against them.
fn draw_pebbles(fb: &mut Framebuffer, map: &Map, cam: Camera) {
    for (tx, ty, _, _) in visible(map, cam) {
        let c = match map.tile(tx as usize, ty as usize) {
            Tile::Low | Tile::Ramp => palette::PEBBLE_LOW,
            Tile::High => palette::PEBBLE_HIGH,
            Tile::Cliff if jumps::face(map, tx, ty) == Some(Face::North) => palette::SHADE_PEBBLE,
            _ => continue,
        };
        {
            let mut h = (tx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (ty as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
            for _ in 0..7 {
                h ^= h >> 29;
                h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                h ^= h >> 32;
                let (x, y, w) = ((h & 31) as i32, ((h >> 5) & 31) as i32, 1 + ((h >> 10) & 1) as i32);
                let (sx, sy) = (tx * TILE_PX + x - cam.x, ty * TILE_PX + y - cam.y);
                if (0..VIEW_H).contains(&sy) {
                    fb.fill_rect(sx, sy, w.min(TILE_PX - x), 1, c);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_body_fades_before_its_usual_cutoff() {
        let mut d = SpriteDemo::new(false);
        let id = d.ids_of("megabeast")[0];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        for l in &mut d.looks {
            l.dead = Some(BODY_LIES);
        }
        let mut pixels = |remaining| {
            d.looks[i].dead = Some(BODY_LIES - remaining);
            let (x, y, _, _) = d.frame_rect(i);
            let mut fb = Framebuffer::new();
            d.draw_units(&mut fb, Camera { x, y });
            fb.px.iter().filter(|&&p| p != 0).count()
        };
        let full = pixels(TICKS_PER_SECOND / 2);
        let half = pixels(TICKS_PER_SECOND / 4);
        assert!(half > 0 && half < full);
        assert_eq!(pixels(0), 0);
    }

    #[test]
    fn facing_follows_the_heading_and_holds_near_a_boundary() {
        assert_eq!(facing_toward((0.0, 1.0), 4), 0, "south");
        assert_eq!(facing_toward((1.0, 0.0), 0), 2, "east");
        assert_eq!(facing_toward((0.0, -1.0), 0), 4, "north");
        assert_eq!(facing_toward((-1.0, 1.0), 0), 7, "south-west");
        // 25° east of south is past the half-octant but within the slack: stays south.
        let a = 25f32.to_radians();
        assert_eq!(facing_toward((a.sin(), a.cos()), 0), 0);
        let a = 35f32.to_radians();
        assert_eq!(facing_toward((a.sin(), a.cos()), 0), 1);
    }

    #[test]
    fn turning_takes_the_short_way() {
        assert_eq!(turn_one(0, 2), 1);
        assert_eq!(turn_one(0, 6), 7);
        assert_eq!(turn_one(7, 1), 0);
        assert_eq!(turn_one(3, 3), 3);
    }

    /// Walking a known distance advances the walk by distance over stride, and a
    /// unit that arrives stands.
    #[test]
    fn walks_by_distance_and_stands_on_arrival() {
        let mut d = SpriteDemo::new(false);
        // The east one of the two, with open ground ahead.
        let id = d.ids_of("dinosaur")[1];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        let start = d.world.units[i].pos;
        d.selected = vec![id];
        // Due east along the open south edge of the map.
        let (sx, sy) = (start.x / SUB, start.y / SUB);
        d.command(sx + 200, sy);
        // A few ticks to turn east, then measure.
        for _ in 0..5 {
            d.step();
        }
        assert_eq!(d.looks[i].facing, 2, "faces east");
        let phase0 = d.looks[i].phase;
        let mut walked = 0.0;
        for _ in 0..25 {
            let before = px(d.world.units[i].pos);
            d.step();
            let after = px(d.world.units[i].pos);
            walked += (after.0 - before.0).hypot(after.1 - before.1);
        }
        assert!(walked > 60.0, "walked {walked}");
        assert_eq!(d.looks[i].still, 0);
        let want = walked / d.sprites.units[1].stride[2];
        let got = d.looks[i].phase - phase0;
        assert!((got - want).abs() < 0.01, "advanced {got} frames, against {want}");
        for _ in 0..200 {
            d.step();
        }
        assert!(!d.world.units[i].is_moving());
        assert_eq!(d.frame(i), &d.sprites.units[1].stand[2], "stands facing east");
    }

    /// F has a selected Megabeast make its crystal shot in place, frame by frame, then
    /// stand again; a move order cuts it short. A unit with no attack ignores it.
    #[test]
    fn the_megabeast_fires_in_place_then_stands() {
        let mut d = SpriteDemo::new(false);
        let mega = d.ids_of("megabeast")[0];
        let i = d.world.units.iter().position(|u| u.id == mega).unwrap();
        let k = d.world.units[i].kind;
        let facing = d.looks[i].facing;
        let n = d.sprites.units[k].attack[facing].len();
        assert_eq!(n, 8);
        let scout = d.ids_of("scout")[0];
        d.selected = vec![mega, scout];
        d.fire_selected();
        let start = d.world.units[i].pos;
        let mut shown = Vec::new();
        for _ in 0..(n as u32 * TICKS_PER_SECOND / ACT_FPS + 2) {
            d.step();
            if let Some((a, t)) = d.looks[i].act {
                assert_eq!(a, Act::Ranged);
                shown.push(act_frame(t));
            }
        }
        shown.dedup();
        assert_eq!(shown, (0..n).collect::<Vec<_>>(), "every frame, in order");
        assert_eq!(d.world.units[i].pos, start, "in place");
        assert_eq!(d.frame(i), &d.sprites.units[k].stand[facing], "stands again");
        assert!(d.looks.iter().enumerate().all(|(j, l)| j == i || l.act.is_none()), "only the Megabeast attacks");
        d.fire_selected();
        d.step();
        assert!(d.looks[i].act.is_some());
        let (x, y) = (start.x / SUB, start.y / SUB);
        d.command(x, y + 150);
        for _ in 0..10 {
            d.step();
        }
        assert!(d.looks[i].act.is_none(), "the move cut it short");
    }

    /// The crystal shot lobs a crystal from the burst on the Megabeast's back as the attack
    /// reaches its burst frame; the crystal comes down upright `SHOT_RANGE` px ahead in its
    /// facing, `SHOT_TICKS` later, and shatters there, the impact playing its frames once.
    #[test]
    fn the_crystal_shot_lobs_a_crystal_that_shatters_ahead() {
        let mut d = SpriteDemo::new(false);
        let mega = d.ids_of("megabeast")[0];
        let i = d.world.units.iter().position(|u| u.id == mega).unwrap();
        let k = d.world.units[i].kind;
        let s = &d.sprites.units[k];
        assert_eq!((s.shot.len(), s.hit.len()), (8, 4));
        assert!(s.launch.iter().all(|l| l.lift > 50.0 && l.dy == 0.0), "it leaves from its back, high up");
        for (e, w) in [(1, 7), (2, 6), (3, 5)] {
            assert_eq!(s.launch[e].dx, -s.launch[w].dx, "the west side mirrors the east");
        }
        assert!(d.sprites.units.iter().filter(|u| !["megabeast", "beetle2", "beetle1"].contains(&u.name.as_str())).all(|u| u.shot.is_empty()));
        d.selected = vec![mega];
        d.fire_selected();
        let facing = d.looks[i].facing;
        let start = px(d.world.units[i].pos);
        let mut ticks = 0;
        while d.shots.is_empty() {
            d.step();
            ticks += 1;
            assert!(ticks < 30, "it fires");
        }
        let (_, t) = d.looks[i].act.expect("still attacking");
        let la = d.sprites.units[k].launch[facing];
        assert_eq!(act_frame(t), la.frame);
        let shot = d.shots[0];
        assert_eq!((shot.from, shot.lift), ((start.0 + la.dx, start.1 + la.dy), la.lift), "from the burst, above its shadow");
        let ahead = facing as f32 * TAU / 8.0;
        let to = (shot.from.0 + SHOT_RANGE * ahead.sin(), shot.from.1 + SHOT_RANGE * ahead.cos());
        assert!((shot.to.0 - to.0).abs() < 0.01 && (shot.to.1 - to.1).abs() < 0.01, "ahead in its facing");
        for _ in 1..SHOT_TICKS {
            d.step();
        }
        assert_eq!(d.shots.len(), 1);
        assert_eq!(d.shots[0].turn(8), 0, "upright as it comes down");
        let ((x, y), lift) = d.shots[0].place();
        assert!((x - to.0).abs() < 12.0 && (y - to.1).abs() < 12.0 && lift < la.lift / 4.0);
        d.step();
        assert!(d.shots.is_empty(), "it lands");
        assert_eq!(d.hits.len(), 1);
        assert_eq!(d.hits[0].at, to);
        let mut shown = Vec::new();
        while let Some(h) = d.hits.first() {
            shown.push(act_frame(h.t));
            d.step();
        }
        shown.dedup();
        assert_eq!(shown, (0..4).collect::<Vec<_>>(), "the impact plays once, in order");
    }

    /// D has a selected Megabeast gore in place, its gore's frames in order, then stand
    /// again. A unit with no melee attack ignores it.
    #[test]
    fn the_megabeast_gores_in_place_then_stands() {
        let mut d = SpriteDemo::new(false);
        let mega = d.ids_of("megabeast")[0];
        let i = d.world.units.iter().position(|u| u.id == mega).unwrap();
        let k = d.world.units[i].kind;
        let facing = d.looks[i].facing;
        let n = d.sprites.units[k].melee[facing].len();
        assert_eq!(n, 8);
        assert!(d.sprites.units[k].melee.iter().all(|m| m.len() == 8), "in every facing");
        let scout = d.ids_of("scout")[0];
        d.selected = vec![mega, scout];
        d.gore_selected();
        let start = d.world.units[i].pos;
        let mut shown = Vec::new();
        for _ in 0..(n as u32 * TICKS_PER_SECOND / ACT_FPS + 2) {
            d.step();
            if d.looks[i].act.is_some() {
                let f = d.frame(i);
                shown.push(d.sprites.units[k].melee[facing].iter().position(|m| m == f).expect("a gore frame"));
            }
        }
        shown.dedup();
        assert_eq!(shown, (0..n).collect::<Vec<_>>(), "every frame, in order");
        assert_eq!(d.world.units[i].pos, start, "in place");
        assert_eq!(d.frame(i), &d.sprites.units[k].stand[facing], "stands again");
        assert!(d.looks.iter().enumerate().all(|(j, l)| j == i || l.act.is_none()), "only the Megabeast gores");
    }

    /// S has a selected Megabeast flare its crest in place, its special's frames in order,
    /// then stand again, in every facing. A unit with no special ignores it.
    #[test]
    fn the_megabeast_flares_its_crest_in_place_then_stands() {
        let mut d = SpriteDemo::new(false);
        let mega = d.ids_of("megabeast")[0];
        let i = d.world.units.iter().position(|u| u.id == mega).unwrap();
        let k = d.world.units[i].kind;
        assert!(d.sprites.units[k].special.iter().all(|m| m.len() == 8), "in every facing");
        let scout = d.ids_of("scout")[0];
        d.selected = vec![mega, scout];
        for facing in 0..8 {
            (d.looks[i].facing, d.looks[i].want) = (facing, facing);
            d.special_selected();
            let start = d.world.units[i].pos;
            let n = d.sprites.units[k].special[facing].len();
            let mut shown = Vec::new();
            for _ in 0..(n as u32 * TICKS_PER_SECOND / ACT_FPS + 2) {
                d.step();
                if d.looks[i].act.is_some() {
                    let f = d.frame(i);
                    shown.push(d.sprites.units[k].special[facing].iter().position(|m| m == f).expect("a special frame"));
                }
            }
            shown.dedup();
            assert_eq!(shown, (0..n).collect::<Vec<_>>(), "every frame, in order, facing {facing}");
            assert_eq!(d.world.units[i].pos, start, "in place");
            assert_eq!(d.frame(i), &d.sprites.units[k].stand[facing], "stands again");
            assert!(d.looks.iter().enumerate().all(|(j, l)| j == i || l.act.is_none()), "only the Megabeast flares");
        }
    }

    /// S has a beetle in the air glow there (Henry, of both: "passes"): its special in the
    /// air, every frame in order, in place, in every facing; then it beats its wings again.
    #[test]
    fn the_beetles_glow_in_the_air() {
        for name in ["beetle2", "beetle1"] {
            let mut d = SpriteDemo::new(false);
            let id = d.ids_of(name)[0];
            let i = d.world.units.iter().position(|u| u.id == id).unwrap();
            let k = d.world.units[i].kind;
            assert!(d.sprites.units[k].air_special.iter().all(|m| m.len() == 8), "{name} in every facing");
            d.selected = vec![id];
            d.fly_selected();
            while d.looks[i].wing != Wing::Up {
                d.step();
            }
            for _ in 0..30 {
                d.step();
            }
            for facing in 0..8 {
                (d.looks[i].facing, d.looks[i].want) = (facing, facing);
                d.special_selected();
                let start = d.world.units[i].pos;
                let s = d.sprites.units[k].air_special[facing].clone();
                let mut shown = Vec::new();
                for _ in 0..(s.len() as u32 * TICKS_PER_SECOND / ACT_FPS + 2) {
                    d.step();
                    if d.looks[i].act.is_some() {
                        shown.push(s.iter().position(|m| m == d.frame(i)).expect("a special frame in the air"));
                    }
                }
                shown.dedup();
                assert_eq!(shown, (0..s.len()).collect::<Vec<_>>(), "{name}: every frame, in order, facing {facing}");
                assert_eq!(d.world.units[i].pos, start, "{name} in place");
                assert!(d.sprites.units[k].fly[facing].contains(d.frame(i)), "{name} beats its wings again, facing {facing}");
            }
        }
    }

    /// G has a 1x1 beetle in the air work there (Henry, of its poke: "It passes"): its work
    /// in the air, looped, every frame in order, in place, in every facing, until G again
    /// stops it and it beats its wings again; landing ends it too. The 2x2, which has no work
    /// in the air, ignores G there.
    #[test]
    fn the_1x1_beetle_works_in_the_air() {
        for name in ["beetle1", "beetle2"] {
            let mut d = SpriteDemo::new(false);
            let id = d.ids_of(name)[0];
            let i = d.world.units.iter().position(|u| u.id == id).unwrap();
            let k = d.world.units[i].kind;
            let works = name == "beetle1";
            assert!(d.sprites.units[k].air_work.iter().all(|m| m.len() == if works { 8 } else { 0 }), "{name}");
            d.selected = vec![id];
            d.fly_selected();
            while d.looks[i].wing != Wing::Up {
                d.step();
            }
            for _ in 0..30 {
                d.step();
            }
            for facing in 0..8 {
                (d.looks[i].facing, d.looks[i].want) = (facing, facing);
                d.work_selected();
                assert_eq!(d.looks[i].work.is_some(), works, "{name} facing {facing}");
                if !works {
                    continue;
                }
                let start = d.world.units[i].pos;
                let w = d.sprites.units[k].air_work[facing].clone();
                let mut shown = Vec::new();
                for _ in 0..(2 * w.len() as u32 * TICKS_PER_SECOND / ACT_FPS) {
                    d.step();
                    shown.push(w.iter().position(|m| m == d.frame(i)).expect("a work frame in the air"));
                }
                shown.dedup();
                let looped: Vec<usize> = (0..w.len()).chain(0..w.len()).collect();
                assert!(shown.len() > w.len(), "{name} loops, facing {facing}");
                assert_eq!(shown[..], looped[..shown.len()], "{name}: every frame, in order, looping, facing {facing}");
                assert_eq!(d.world.units[i].pos, start, "{name} in place");
                d.work_selected();
                d.step();
                assert!(d.looks[i].work.is_none() && d.sprites.units[k].fly[facing].contains(d.frame(i)), "G stops it, facing {facing}");
            }
            if works {
                d.work_selected();
                d.fly_selected();
                assert!(d.looks[i].work.is_none(), "landing ends it");
            }
        }
    }

    /// G has a selected Megabeast work in place, its dig looping frame by frame, until G
    /// again stops it or a move or an attack ends it. A unit that can't work ignores it.
    #[test]
    fn the_megabeast_works_in_place_until_moved() {
        let mut d = SpriteDemo::new(false);
        let mega = d.ids_of("megabeast")[0];
        let i = d.world.units.iter().position(|u| u.id == mega).unwrap();
        let k = d.world.units[i].kind;
        let facing = d.looks[i].facing;
        let n = d.sprites.units[k].work[facing].len();
        assert_eq!(n, 8);
        let scout = d.ids_of("scout")[0];
        d.selected = vec![mega, scout];
        d.work_selected();
        let start = d.world.units[i].pos;
        let mut shown = Vec::new();
        for _ in 0..(2 * n as u32 * TICKS_PER_SECOND / ACT_FPS) {
            d.step();
            let f = d.frame(i);
            shown.push(d.sprites.units[k].work[facing].iter().position(|w| w == f).expect("a work frame"));
        }
        shown.dedup();
        assert_eq!(shown, (0..n).chain(0..n).collect::<Vec<_>>(), "every frame, in order, looping");
        assert_eq!(d.world.units[i].pos, start, "in place");
        // The scout gathers too; no one else works.
        let sc = d.world.units.iter().position(|u| u.id == scout).unwrap();
        assert!(d.looks[sc].work.is_some(), "the scout works too");
        assert!(d.looks.iter().enumerate().all(|(j, l)| j == i || j == sc || l.work.is_none()), "only the selected work");
        d.work_selected();
        d.step();
        assert_eq!(d.frame(i), &d.sprites.units[k].stand[facing], "G again: it stands");
        d.work_selected();
        d.step();
        assert!(d.looks[i].work.is_some());
        d.fire_selected();
        assert!(d.looks[i].work.is_none() && d.looks[i].act.is_some(), "an attack ends work");
        for _ in 0..30 {
            d.step();
        }
        d.work_selected();
        let (x, y) = (start.x / SUB, start.y / SUB);
        d.command(x, y + 150);
        for _ in 0..10 {
            d.step();
        }
        assert!(d.looks[i].work.is_none(), "the move ended it");
    }

    /// The beetle jumps a cliff by flying. Ordered onto the plateau from the low ground, it
    /// walks to the east face, takes off there, flies across, lands on the plateau and walks
    /// on; ordered off the north edge, it does the same going down. It flies only across the
    /// cliff: it's on the ground at the start and the end of each.
    #[test]
    fn the_beetle_jumps_cliffs_by_taking_off_and_landing() {
        let mut d = SpriteDemo::new(false);
        let id = d.ids_of("beetle2")[0];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        for (goal, high) in [((18, 6), true), ((17, 2), false)] {
            let target = Pos::tile_center(goal.0, goal.1);
            d.order(&[id], target);
            assert!(d.trips[i].is_some(), "no jump on the way to {goal:?}");
            let (mut rose, mut fell, mut up) = (None, None, 0);
            for t in 0..30 * TICKS_PER_SECOND {
                d.step();
                let l = &d.looks[i];
                let p = px(d.world.units[i].pos);
                if rose.is_none() && matches!(l.wing, Wing::Rising(_)) {
                    rose = Some(p);
                }
                if fell.is_none() && matches!(l.wing, Wing::Falling(_)) {
                    fell = Some((p, l.facing));
                }
                up += (l.wing == Wing::Up) as u32;
                if rose.is_some() && d.trips[i].is_none() && !d.world.units[i].is_moving() && l.wing == Wing::Ground && l.still >= STAND_AFTER {
                    break;
                }
                assert!(t + 1 < 30 * TICKS_PER_SECOND, "it never got to {goal:?}");
            }
            let (Some(a), Some((b, facing))) = (rose, fell) else { panic!("it didn't take off and land on the way to {goal:?}") };
            // Landing on the plateau, it comes down with all of it over the plateau, none
            // hanging back over the cliff. Henry: "the west-facing jump lands too early".
            if high {
                let kind = d.world.units[i].kind;
                let stand = &d.sprites.units[d.skin[kind]].stand[facing];
                for (dx, _) in d.sprites.outline(stand) {
                    let on = d.world.map.tile(((b.0 + dx) / C) as usize, (b.1 / C) as usize);
                    assert_eq!(on, Tile::High, "landing at {b:?}, its picture at x {} is over {on:?}", b.0 + dx);
                }
            }
            assert!(up > 0, "it never flew");
            // It flew across the cliff, a few tiles, not the whole way.
            let across = dist(a, b);
            assert!((C..5.0 * C).contains(&across), "it flew {across} px, from {a:?} to {b:?}");
            let p = px(d.world.units[i].pos);
            let on = d.world.map.tile((p.0 / C) as usize, (p.1 / C) as usize);
            assert_eq!(on == Tile::High, high, "it stopped at {p:?} on {on:?}");
            assert!(dist(p, px(target)) < 1.5 * C, "it stopped at {p:?}, short of {goal:?}");
        }
    }

    /// The showcase's Megabeast walks its lap, firing and working on the way, and ends
    /// it where it began, within a pixel, so a recording of one lap loops.
    #[test]
    fn the_showcase_lap_ends_where_it_began() {
        let mut d = SpriteDemo::showcase(false);
        let i = d.star();
        let (start, beat0) = (d.world.units[i].pos, d.showcase.unwrap().0);
        let (mut fired, mut worked) = (false, false);
        while d.showcase.unwrap().0 < beat0 + SHOWCASE.len() {
            d.step();
            fired |= d.looks[i].act.is_some();
            worked |= d.looks[i].work.is_some();
        }
        let end = d.world.units[i].pos;
        assert!(fired && worked);
        assert!((end.x - start.x).abs() < SUB && (end.y - start.y).abs() < SUB, "{start:?} to {end:?}");
    }

    /// The beetle's showcase lap: it jumps onto the plateau and off it by taking off and
    /// landing, rakes and fires at the stops, and ends the lap where it began.
    #[test]
    fn the_beetle_showcase_lap_jumps_works_and_ends_where_it_began() {
        let mut d = SpriteDemo::showcase(true);
        let i = d.star();
        assert_eq!(d.sprite(i).name, "beetle2");
        let (start, beat0) = (d.world.units[i].pos, d.showcase.unwrap().0);
        let (mut fired, mut worked, mut took_off, mut was) = (false, false, 0, d.looks[i].wing);
        while d.showcase.unwrap().0 < beat0 + BEETLE_SHOWCASE.len() {
            d.step();
            let l = &d.looks[i];
            fired |= l.act.is_some();
            worked |= l.work.is_some();
            took_off += (was == Wing::Ground && matches!(l.wing, Wing::Rising(_))) as u32;
            was = l.wing;
        }
        let end = d.world.units[i].pos;
        assert!(fired && worked);
        assert_eq!(took_off, 2, "it should jump up the plateau and off it");
        assert!((end.x - start.x).abs() < SUB && (end.y - start.y).abs() < SUB, "{start:?} to {end:?}");
    }

    #[test]
    fn clicking_a_unit_selects_it_and_empty_ground_clears() {
        let mut d = SpriteDemo::new(false);
        let id = d.ids_of("megabeast")[0];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        let (x, y) = (d.world.units[i].pos.x / SUB, d.world.units[i].pos.y / SUB);
        // The middle of its picture is its body.
        let (l, t, w, h) = d.frame_rect(i);
        d.click(l + w / 2, t + h / 2);
        assert_eq!(d.selected, vec![id]);
        d.click(x + 200, y + 100);
        assert!(d.selected.is_empty());
        d.select_box(0, 0, 350, 300);
        assert_eq!(d.selected.len(), 6, "the scouts");
    }

    /// In the walks scene, every unit shows all eight facings walking within 13 seconds,
    /// staying in its own band and column, and a one-pace column advances its walk by
    /// the same stride whichever way it faces.
    #[test]
    fn the_walks_scene_shows_every_facing_at_each_pace() {
        let mut d = SpriteDemo::walks();
        assert_eq!(d.world.units.len(), 3 * d.sprites.units.len());
        let sauropod = d.ids_of("sauropod")[1];
        let mut poses = Vec::new();
        let mut seen = vec![[false; 8]; d.world.units.len()];
        for _ in 0..(13 * TICKS_PER_SECOND) {
            d.step();
            for (i, u) in d.world.units.iter().enumerate() {
                let l = &d.looks[i];
                assert!(l.still < STAND_AFTER && l.air.is_none());
                seen[i][l.facing] = true;
                // In the middle column the sauropod plays a full 16-pose cycle
                // before the first turn, at about 12 frames per second.
                if u.id == sauropod && l.facing == 2 && poses.len() < 17 {
                    let walk = &d.sprite(i).walk[2];
                    let pose = walk.iter().position(|f| std::ptr::eq(f, d.frame(i))).unwrap();
                    if poses.last() != Some(&pose) {
                        poses.push(pose);
                    }
                }
                let (x, y) = px(u.pos);
                let (m, band) = (i % 3, (i / 3) as f32 * (WALKS_BAND * TILE_PX) as f32);
                assert!(x > 320.0 * m as f32 + 40.0 && x < 320.0 * (m + 1) as f32 - 40.0, "unit {i} at {x}");
                assert!(y > band + 90.0 && y < band + (WALKS_BAND * TILE_PX) as f32, "unit {i} at {y}");
            }
        }
        assert!(seen.iter().all(|f| f.iter().all(|&s| s)), "{seen:?}");
        assert_eq!(poses, (0..16).chain([0]).collect::<Vec<_>>());
        let mega = &d.looks[6..9];
        assert_eq!(mega[0].stride, d.sprites.units[2].stride);
        assert!(mega[1].stride.iter().all(|&s| s == d.sprites.units[2].stride[2]));
        assert!(mega[2].stride.iter().all(|&s| s == mega[2].stride[0]));
    }

    /// Henry: "there's a bug where the Dino's nose clips through the terrain sometimes."
    /// Through the whole script, no part of a unit on the low ground below a cliff's
    /// height is drawn inside the rock, walking, crouching to jump or landing. It may
    /// touch it, by a few pixels: a scout walking along the foot of a cliff puts a foot
    /// 2 px into the bottom of the face.
    #[test]
    fn no_unit_reaches_into_the_rock() {
        const TOUCH: f32 = 3.0;
        let mut d = SpriteDemo::new(true);
        let mut bad = Vec::new();
        for _ in 0..840 {
            d.step();
            for i in 0..d.world.units.len() {
                let (u, l) = (&d.world.units[i], &d.looks[i]);
                if let (Some(f), Some(t)) = (l.air, d.timings[d.skin[u.kind]][l.facing].as_ref())
                    && (t.a0..=t.a1).contains(&f)
                {
                    continue;
                }
                // A flier in the air is above the rock.
                if l.wing.up() {
                    continue;
                }
                let feet = px(u.pos);
                let (left, top, _, _) = d.frame_rect(i);
                let frame = d.frame(i);
                let inside = (0..frame.h).flat_map(|y| (0..frame.w).map(move |x| (x, y))).filter(|&(x, y)| d.sprites.pixel(frame, x, y) != 0).find(|&(x, y)| {
                    let (wx, wy) = (left as f32 + x as f32 + 0.5, top as f32 + y as f32 + 0.5);
                    jumps::in_rock(&d.world.map, feet, wx, feet.1 - wy, TOUCH)
                });
                if let Some((x, y)) = inside {
                    let shows = match l.air {
                        Some(f) => format!("jump frame {f}"),
                        None if l.still >= STAND_AFTER => "standing".into(),
                        None => "walking".into(),
                    };
                    bad.push(format!("t {} {} {} facing {} {shows} at {:?}: pixel {x},{y}", d.world.tick, d.world.kinds[u.kind].name, u.id, l.facing, feet));
                }
            }
        }
        assert!(bad.is_empty(), "{} ticks, first: {:?}", bad.len(), &bad[..bad.len().min(8)]);
    }

    /// T has the beetle take off where it stands, its landing's frames played backwards, then
    /// fly as the sim moves fliers, straight across the plateau's cliffs, beating its wings; T
    /// again has it land, its landing's frames in order, and it walks again. Over a cliff, it
    /// flies on to ground it can stand on first.
    #[test]
    fn the_beetle_takes_off_flies_over_the_cliffs_and_lands() {
        let mut d = SpriteDemo::new(false);
        let id = d.ids_of("beetle2")[0];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        let k = d.world.units[i].kind;
        let facing = d.looks[i].facing;
        let land = d.sprites.units[k].land[facing].clone();
        d.selected = vec![id, d.ids_of("megabeast")[0]];
        d.fly_selected();
        let start = d.world.units[i].pos;
        let mut shown = Vec::new();
        while d.looks[i].wing != Wing::Up {
            d.step();
            if d.looks[i].wing.turning() {
                shown.push(land.iter().position(|f| f == d.frame(i)).expect("a landing frame"));
            }
            assert!(shown.len() < 100, "it never got up");
        }
        shown.dedup();
        assert_eq!(shown, (0..land.len()).rev().collect::<Vec<_>>(), "the landing, backwards");
        assert_eq!(d.world.units[i].pos, start, "in place");
        assert!(d.world.kinds[d.world.units[i].kind].flies());
        assert!(d.looks.iter().enumerate().all(|(j, l)| j == i || l.wing == Wing::Ground), "only the beetle flies");
        // Across the plateau, west to east over both its cliffs, then back to its west cliff.
        let (y, x0, x1) = (6 * TILE_PX + 16, 8 * TILE_PX, 26 * TILE_PX);
        d.order(&[id], Pos::new(x0 * SUB, y * SUB));
        let mut beats = std::collections::BTreeSet::new();
        for _ in 0..400 {
            d.step();
            beats.insert(d.sprites.units[k].fly[d.looks[i].facing].iter().position(|f| f == d.frame(i)).expect("a wing beat"));
        }
        assert_eq!(beats.len(), d.sprites.units[k].fly[0].len(), "every wing beat");
        d.order(&[id], Pos::new(x1 * SUB, y * SUB));
        let mut over_rock = false;
        for _ in 0..400 {
            d.step();
            let (tx, ty) = d.world.units[i].pos.tile();
            over_rock |= d.world.map.tile(tx as usize, ty as usize) == Tile::Cliff;
        }
        assert!(over_rock, "straight over the cliffs");
        assert!((d.world.units[i].pos.x / SUB - x1).abs() < 24, "it got there: {:?}", d.world.units[i].pos);
        // Over the west cliff, it can't land: it flies on to the nearest ground and lands there.
        d.order(&[id], Pos::tile_center(12, 6));
        for _ in 0..400 {
            d.step();
        }
        d.fly_selected();
        assert_eq!(d.looks[i].wing, Wing::Seeking);
        let mut shown = Vec::new();
        for _ in 0..200 {
            d.step();
            if let Wing::Falling(_) = d.looks[i].wing {
                let f = d.looks[i].facing;
                shown.push(d.sprites.units[k].land[f].iter().position(|fr| fr == d.frame(i)).expect("a landing frame"));
            }
        }
        shown.dedup();
        assert_eq!(shown, (0..land.len()).collect::<Vec<_>>(), "the landing, in order");
        assert_eq!(d.looks[i].wing, Wing::Ground);
        assert_eq!(d.world.units[i].kind, k, "on the ground, it walks");
        assert!(d.ground_open(i));
        let f = d.looks[i].facing;
        assert_eq!(d.frame(i), &d.sprites.units[k].stand[f], "it stands");
    }

    /// F has the beetle fire its horn, from the ground and from the air: the horn leaves its
    /// nose at the attack's firing frame, flies straight at the horn's speed, point-first, and
    /// comes down to strike a spot ahead, where its splinters burst a tick a frame.
    #[test]
    fn the_beetle_fires_its_horn_straight_from_the_ground_and_the_air() {
        let mut d = SpriteDemo::new(false);
        let id = d.ids_of("beetle2")[0];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        let k = d.world.units[i].kind;
        let (speed, ticks_per_hit, strike) = d.sprites.units[k].straight.expect("a straight shot");
        d.selected = vec![id];
        for air in [false, true] {
            if air {
                d.fly_selected();
                while d.looks[i].wing != Wing::Up {
                    d.step();
                }
                for _ in 0..30 {
                    d.step();
                }
            }
            for facing in [0, 2, 3, 5] {
                (d.looks[i].facing, d.looks[i].want) = (facing, facing);
                d.fire_selected();
                let start = px(d.world.units[i].pos);
                let mut t = 0;
                while d.shots.is_empty() {
                    d.step();
                    t += 1;
                    assert!(t < 30, "it fires");
                }
                let s = &d.sprites.units[k];
                let la = if air { s.air_launch[facing] } else { s.launch[facing] };
                let (n, n_hit) = (s.shot.len(), s.hit.len() as u32);
                let shot = d.shots[0];
                assert_eq!((shot.from, shot.lift, shot.strike), ((start.0 + la.dx, start.1 + la.dy), la.lift, Some(strike)));
                assert_eq!(shot.ticks, (SHOT_RANGE / speed).round() as u32, "at the horn's speed");
                // Point-first: the turn's angle is the heading's, within half a turn.
                let heading = (shot.to.1 - strike - (shot.from.1 - shot.lift)).atan2(shot.to.0 - shot.from.0).to_degrees();
                let off = (shot.frame(n) as f32 * 360.0 / n as f32 - heading).rem_euclid(360.0);
                assert!(off.min(360.0 - off) <= 360.0 / n as f32 / 2.0 + 0.01, "facing {facing}: turn {} for {heading}", shot.frame(n));
                let mut lifts = Vec::new();
                while !d.shots.is_empty() {
                    lifts.push(d.shots[0].place().1);
                    d.step();
                }
                assert!(lifts.windows(2).all(|w| (w[1] - w[0]) * (strike - la.lift) >= 0.0), "a straight line down: {lifts:?}");
                let h = d.hits[0];
                assert_eq!(h.at, shot.to);
                let mut ticks = 0;
                while !d.hits.is_empty() {
                    d.step();
                    ticks += 1;
                }
                assert_eq!(ticks, n_hit * ticks_per_hit, "its burst, a tick a frame");
                while d.looks[i].act.is_some() {
                    d.step();
                }
            }
        }
    }

    /// Runs until every unit of a kind has stopped, checking on the way that no unit
    /// stands on a cliff tile unless it's jumping; returns how many ticks some unit of
    /// the kind spent in the air.
    fn run_until_still(d: &mut SpriteDemo, name: &str, max: u32) -> u32 {
        let ids = d.ids_of(name);
        let mut air = 0;
        for t in 0..max {
            d.step();
            for (i, u) in d.world.units.iter().enumerate() {
                let (tx, ty) = u.pos.tile();
                if d.world.map.tile(tx as usize, ty as usize) == Tile::Cliff {
                    assert!(u.hidden, "unit {} stands on a cliff at tick {t}", u.id);
                }
                if ids.contains(&u.id) && d.looks[i].air.is_some() {
                    air += 1;
                }
            }
            let still = d.world.units.iter().enumerate().filter(|(_, u)| ids.contains(&u.id)).all(|(i, u)| {
                !u.is_moving() && d.trips[i].is_none() && d.looks[i].still >= STAND_AFTER
            });
            if still && t > 10 {
                return air;
            }
        }
        panic!("the {name}s didn't stop in {max} ticks");
    }

    fn tiles_of(d: &SpriteDemo, name: &str) -> Vec<Tile> {
        let ids = d.ids_of(name);
        d.world.units.iter().filter(|u| ids.contains(&u.id)).map(|u| {
            let (tx, ty) = u.pos.tile();
            d.world.map.tile(tx as usize, ty as usize)
        }).collect()
    }

    #[test]
    fn sandbox_rider_stays_airborne_and_projects_a_work_tool() {
        let mut d = SpriteDemo::sandbox();
        let id = d.ids_of("tetra_rider")[0];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        d.selected.push(id);
        d.fly_selected();
        d.step();
        assert_eq!(d.looks[i].wing, Wing::Up);
        assert!(d.world.kinds[d.world.units[i].kind].flies());
        d.work_selected();
        let mut fb = Framebuffer::new();
        for _ in 0..24 {
            d.step();
            let f = d.frame(i);
            assert!(d.sprites.work_tools.contains_key(&(f.x, f.y)));
            d.draw(&mut fb, Camera { x: 160, y: 0 });
        }
    }

    #[test]
    fn sandbox_alien_fighters_can_cross_the_east_cliff_both_ways() {
        for name in ["oct_skirmisher", "ico_mage", "dod_guard"] {
            let mut d = SpriteDemo::sandbox();
            let ids = d.ids_of(name);
            assert_eq!(ids.len(), 1);
            for (x, tile) in [(19, Tile::High), (25, Tile::Low)] {
                d.order(&ids, Pos::tile_center(x, 5));
                assert!(run_until_still(&mut d, name, 600) > 0, "{name}");
                assert_eq!(tiles_of(&d, name), [tile], "{name}");
            }
        }
    }

    #[test]
    fn sandbox_cube_worker_jumps_onto_the_visible_rim_and_walks_off_both_ways() {
        let mut d = SpriteDemo::sandbox();
        let ids = d.ids_of("cube_worker");
        assert_eq!(ids.len(), 1);
        let i = d.world.units.iter().position(|u| u.id == ids[0]).unwrap();
        d.order(&ids, Pos::tile_center(19, 5));
        let mut prev = px(d.world.units[i].pos).0;
        for _ in 0..200 {
            d.step();
            if d.looks[i].air.is_some() {
                break;
            }
            let x = px(d.world.units[i].pos).0;
            assert!(x <= prev, "walked past takeoff and backed up from {prev} to {x}");
            prev = x;
        }
        assert!(d.looks[i].air.is_some());
        assert!(run_until_still(&mut d, "cube_worker", 600) > 0);
        assert_eq!(tiles_of(&d, "cube_worker"), [Tile::High]);
        d.order(&ids, Pos::tile_center(25, 6));
        assert!(run_until_still(&mut d, "cube_worker", 600) > 0);
        assert_eq!(tiles_of(&d, "cube_worker"), [Tile::Low]);
    }

    #[test]
    fn sandbox_giraffe_beetle_fires_and_jumps_both_ways_across_the_east_cliff() {
        let mut d = SpriteDemo::sandbox();
        let ids = d.ids_of("giraffe_beetle");
        assert_eq!(ids.len(), 1);
        d.selected = ids.clone();
        d.fire_selected();
        for tick in 1..=12 {
            d.step();
            assert_eq!(d.shots.len(), usize::from(tick == 12));
        }
        for (x, y, tile) in [(19, 7, Tile::High), (25, 8, Tile::Low)] {
            d.order(&ids, Pos::tile_center(x, y));
            assert!(run_until_still(&mut d, "giraffe_beetle", 600) > 0);
            assert_eq!(tiles_of(&d, "giraffe_beetle"), [tile]);
        }
    }

    #[test]
    fn the_sandbox_kentrosaurus_fires_and_jumps_across_the_west_cliff() {
        let mut d = SpriteDemo::sandbox();
        let ids = d.ids_of("kentrosaurus");
        assert_eq!(ids.len(), 1);
        d.selected = ids.clone();
        d.fire_selected();
        for tick in 1..=12 {
            d.step();
            assert_eq!(d.shots.len(), if tick < 10 { 0 } else if tick < 12 { 1 } else { 2 });
        }
        for (x, y, tile) in [(14, 8, Tile::High), (8, 9, Tile::Low)] {
            d.order(&ids, Pos::tile_center(x, y));
            assert!(run_until_still(&mut d, "kentrosaurus", 600) > 0);
            assert_eq!(tiles_of(&d, "kentrosaurus"), [tile]);
        }
    }

    #[test]
    fn the_sandbox_caecilian_jumps_up_and_down_the_rock_face() {
        let mut d = SpriteDemo::sandbox();
        let ids = d.ids_of("caecilian");
        assert_eq!(ids.len(), 1);
        for (row, tile) in [(7, Tile::High), (12, Tile::Low)] {
            d.order(&ids, Pos::tile_center(20, row));
            assert!(run_until_still(&mut d, "caecilian", 600) > 0, "walked to row {row}");
            assert_eq!(tiles_of(&d, "caecilian"), [tile]);
        }
    }

    #[test]
    fn scouts_jump_up_onto_the_plateau_and_down_off_it() {
        let mut d = SpriteDemo::new(false);
        let ids = d.ids_of("scout");
        d.order(&ids, Pos::tile_center(16, 6));
        assert!(run_until_still(&mut d, "scout", 600) > 0, "they jumped");
        assert!(tiles_of(&d, "scout").iter().all(|&t| t == Tile::High), "all on the plateau");
        d.order(&ids, Pos::tile_center(25, 7));
        assert!(run_until_still(&mut d, "scout", 600) > 0);
        assert!(tiles_of(&d, "scout").iter().all(|&t| t == Tile::Low));
    }

    /// The Megabeast jumps too, now that it has a jump: up the plateau's east face, not by
    /// the ramp, and down off it again.
    #[test]
    fn the_megabeast_jumps_up_onto_the_plateau_and_down_off_it() {
        let mut d = SpriteDemo::new(false);
        let ids = d.ids_of("megabeast");
        d.order(&ids, Pos::tile_center(17, 6));
        assert!(run_until_still(&mut d, "megabeast", 900) > 0, "it jumped");
        assert!(tiles_of(&d, "megabeast").iter().all(|&t| t == Tile::High), "on the plateau");
        d.order(&ids, Pos::tile_center(28, 12));
        assert!(run_until_still(&mut d, "megabeast", 900) > 0, "it jumped down");
        assert!(tiles_of(&d, "megabeast").iter().all(|&t| t == Tile::Low));
    }

    #[test]
    fn dinosaurs_cross_the_plateau_by_its_rock_face_and_its_north_edge() {
        let mut d = SpriteDemo::new(false);
        let ids = d.ids_of("dinosaur");
        d.order(&ids, Pos::tile_center(14, 2));
        let air = run_until_still(&mut d, "dinosaur", 600);
        // Two jumps each, of about half a second in the air or more.
        assert!(air >= 2 * 2 * 8, "{air} ticks in the air");
        let rows: Vec<i32> = d.world.units.iter().filter(|u| ids.contains(&u.id)).map(|u| u.pos.tile().1).collect();
        assert!(rows.iter().all(|&r| r <= 3), "north of the plateau: rows {rows:?}");
    }

    /// An order given mid-jump waits for the landing.
    #[test]
    fn an_order_mid_jump_waits_for_the_landing() {
        let mut d = SpriteDemo::new(false);
        let ids = d.ids_of("dinosaur");
        d.order(&ids, Pos::tile_center(14, 7));
        let mut t = 0;
        while d.looks.iter().all(|l| l.air.is_none()) {
            d.step();
            t += 1;
            assert!(t < 300, "no jump");
        }
        d.order(&ids, Pos::tile_center(26, 12));
        run_until_still(&mut d, "dinosaur", 900);
        assert!(tiles_of(&d, "dinosaur").iter().all(|&t| t == Tile::Low));
    }
    /// C and X cycle the blue side's main colors 1 and 2 through the skins and back to as drawn:
    /// the blue side's shells take the skin, shaded as drawn; the red side's stay as drawn.
    #[test]
    fn c_and_x_cycle_the_blue_sides_colors() {
        let mut d = SpriteDemo::new(false);
        use crate::sprites::{OWN_FIRST, Part};
        // How far the Megabeast's shell is drawn from a skin's shades, or its own, on a side.
        let far = |d: &SpriteDemo, side: usize, skin: Option<colors::Rgb>| {
            let u = d.sprites.units.iter().position(|u| u.name == "megabeast").unwrap();
            let (own, pal) = (&d.sprites.palettes[d.sprites.units[u].palette], d.palette());
            let shell = own.colours.iter().enumerate().filter(|(_, c)| c.part == Part::Main);
            shell.map(|(k, c)| {
                let want = skin.map_or(c.rgb, |s| colors::shade(s, c.shade, own.top(Part::Main)));
                let got = pal.rgb(d.tables[u][side][OWN_FIRST + k]);
                got.iter().zip(want).map(|(a, b)| a.abs_diff(b)).max().unwrap()
            }).max().unwrap()
        };
        assert!(far(&d, 0, None) < 32 && far(&d, 1, None) < 32, "{} {}", far(&d, 0, None), far(&d, 1, None));
        for want in 0..colors::SKINS.len() {
            d.cycle_skin(0);
            assert_eq!(d.skins[0], Some(want));
        }
        d.cycle_skin(0);
        assert_eq!(d.skins, [None, None]);
        d.cycle_skin(0);
        d.cycle_skin(1);
        d.cycle_skin(1);
        assert_eq!(d.skins, [Some(0), Some(1)]);
        let skin = Some(colors::SKINS[0].1);
        assert!(far(&d, 0, skin) < 32 && far(&d, 0, None) > 32, "{} {}", far(&d, 0, skin), far(&d, 0, None));
        assert!(far(&d, 1, None) < 32 && far(&d, 1, skin) > 32, "{} {}", far(&d, 1, None), far(&d, 1, skin));
    }
}
