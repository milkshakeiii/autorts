//! Units drawn as their sprites in a match.
//!
//! Henry, 2026-12-10, asked "Shall I go on to drawing the beetles in matches next?": "yes".
//! A unit is drawn as its sprite (`Unit::sprite`), the form the sim times its attacks by and
//! takes its circle from (`autorts_sim::art::form`), a flier as the form's flying twin. It
//! wears its side's team colour and its own two skins, every shade drawn by
//! nearest match to one fixed palette (Henry, 2026-12-10: "would doing closest-match to 256
//! colors make sense?", and on the comparison, "no complaints from me"): the game's own
//! colours, the art's kept ones, the two sides' team bands, and entries built for the skins
//! (`Colours`).
//!
//! How a unit looks follows what the sim does. It faces the way it walks, or what it
//! attacks; it walks by distance, a frame per side-on stride, as the sprite demo does; an
//! attack plays from the tick the sim starts it, reaching its strike or launch frame on the
//! tick the hit lands or the shot leaves, and plays faster when the sim plays it faster; it
//! loops its work while it gathers or builds, facing what it works on; and where it died,
//! its death plays and it lies a while. Fliers are always in the air (the sim never lands
//! them), over everything on the ground. Units cast shadows from the pose being
//! drawn, along the slopes and across cliffs (shadows). Projectiles fly from
//! where the art launches them to where the sim aims them, and land in their impacts: a
//! burst's (the ostrich's pellets) from its two places by turns, each striking somewhere in
//! its spread, and pairs' (the pterosaur's bolts) from both places at once. A beam (the
//! raptor's) is laid from where it leaves to its target, held, then fading, as the sim keeps
//! it. Shots, beams and impacts share a pixel inside the target sprite (`targets`).
//! The simulation still uses the position on the ground.
//! A change of form plays the drawn ground transformation or take-off and landing when
//! available. Other pairs use the team-coloured whirl (`transform`). Finished buildings
//! use the designer's sprite or their automatic beetle picture.
//!
//! *Claude's choices:* with no team colours chosen, the first side is red and the second
//! blue, as the circles were; if both sides have the same one, the second side's is blue (red
//! if the first side's is blue). Buildings, the minimap and the HUD take each side's team
//! colour too. A walk cuts an attack short unless the sim still has its hit or shot to come.

mod effects;
mod targets;
mod work;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use autorts_sim::combat::{CastTarget, Target};
use autorts_sim::data::{AttackType, Resource};
use autorts_sim::game::{Game, GatherPhase, Task};
use autorts_sim::map::TILE_PX;
use autorts_sim::terrain::{Pos, SUB};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::{colors, shadows};
use crate::flame::Flame;
use crate::map_art::MapArt;
use crate::palette::{self, Index, Palette};
use crate::present::{FB_W, Framebuffer};
use crate::sprites::{FIRST_INDEX, Frame, Part, SpriteSet, UnitSprites, body_fade};
use crate::transform::{self, Pixel};
use crate::view::{Camera, VIEW_H, VIEW_W};

pub(crate) mod buildings;

/// Ticks a unit must stand still before it's drawn standing, so a one-tick stall mid-walk
/// doesn't flicker to the standing pose (as in the sprite demo).
const STAND_AFTER: u32 = 3;
/// How far, in degrees, the heading must stray from the facing before it changes, beyond the
/// half-octant, so a unit heading along a boundary doesn't flicker (as in the sprite demo).
const TURN_SLACK: f32 = 8.0;
/// The art's animations play at 10 frames a second, unless sped up to fit.
const ACT_FPS: u64 = 10;
/// How long a body lies once its death has played.
const BODY_LIES: u64 = 3 * TICKS_PER_SECOND as u64;
/// How far below a selected unit's feet its ring reaches, in pixels (as in the sprite demo).
const RING_BELOW: i32 = 3;

/// The projectiles' manifests, for how high a lobbed one arcs and how fast it tumbles, and
/// how long a beam shows.
const PROJECTILES: [(&str, &str); 19] = [
    ("cube_bolt", include_str!("../../../art/aliens/cube_bolt.toml")),
    ("oct_needle", include_str!("../../../art/aliens/oct_needle.toml")),
    ("ico_pulse", include_str!("../../../art/aliens/ico_pulse.toml")),
    ("dod_shell", include_str!("../../../art/aliens/dod_shell.toml")),
    ("tetra_dart", include_str!("../../../art/aliens/tetra_dart.toml")),
    ("crystal", include_str!("../../../art/beetles/crystal.toml")),
    ("horn", include_str!("../../../art/beetles/horn.toml")),
    ("stone", include_str!("../../../art/beetles/stone.toml")),
    ("crossbow_bolt", include_str!("../../../art/beetles/crossbow_bolt.toml")),
    ("beam", include_str!("../../../art/dinosaurs/beam.toml")),
    ("pellet", include_str!("../../../art/dinosaurs/pellet.toml")),
    ("quill", include_str!("../../../art/dinosaurs/quill.toml")),
    ("bolt", include_str!("../../../art/dinosaurs/bolt.toml")),
    ("spit", include_str!("../../../art/amphibians/spit.toml")),
    ("orb", include_str!("../../../art/amphibians/orb.toml")),
    ("croak", include_str!("../../../art/amphibians/croak.toml")),
    ("chime", include_str!("../../../art/amphibians/chime.toml")),
    ("flame", include_str!("../../../art/amphibians/flame.toml")),
    ("pulse", include_str!("../../../art/robots/pulse.toml")),
];

/// A projectile's art: the unit sprite its frames are kept with, and for a lobbed one how
/// high it rises over the straight line and how many ticks each turn of its tumble shows.
struct Projectile {
    name: String,
    sprite: usize,
    apex: f32,
    ticks_per_turn: u64,
    /// For a beam: the ticks it holds and fades, and how high over its target's spot it
    /// strikes.
    beam: Option<(u64, u64, f32)>,
    /// How far from the spot a burst's projectiles strike, at most, in pixels.
    spread: f32,
}

/// A colouring's skins (None for as drawn) and side.
type Colouring = (Option<[u8; 3]>, Option<[u8; 3]>, usize);

/// What a kind of unit is drawn as.
#[derive(Clone, Debug)]
struct KindArt {
    sprite: usize,
    /// Whether it flies: its flying form, always in the air.
    air: bool,
    /// Its colouring on each side (`MatchArt::tables`).
    table: [usize; 2],
    /// Its selection ring's half-width and half-height.
    ring: (i32, i32),
}

/// An attack being played: from the tick the sim started it to its strike or launch frame on
/// the tick the sim lands it, then on at the same pace (or faster, if the sim plays it faster
/// to fit the unit's time between attacks). The sim times an attack the same whichever way
/// its unit faces, by its east facing (`art::TIMED`; Henry, 2026-12-13), so a facing drawn
/// to land sooner than the east one plays up to its own frame more slowly, and one drawn to
/// land later plays up to it faster.
#[derive(Clone, Copy, Debug)]
struct Act {
    kind: AttackType,
    started: u64,
    at: u64,
    at_frame: f32,
    /// Frames a tick after the strike.
    rate: f32,
}

impl Act {
    /// Fit the windup to the simulation's scheduled release, for units and towers alike.
    fn new(a: &autorts_sim::combat::AttackRules, started: u64, at: u64, facing: usize) -> Self {
        let base = a.swing.as_ref().map_or(ACT_FPS, |s| s.fps as u64) as f32 / TICKS_PER_SECOND as f32;
        let (at_frame, rate) = match &a.swing {
            Some(art) => {
                let (normal, actual) = (art.ticks_to(0), (at - started) as u32);
                let rate = if actual > 0 && actual < normal { base * normal as f32 / actual as f32 } else { base };
                (art.at[drawn(facing)] as f32, rate)
            }
            None => (0.0, base),
        };
        Act { kind: a.kind, started, at, at_frame, rate }
    }

    /// Its frame at tick `t`.
    fn frame(&self, t: u64) -> usize {
        if t >= self.at {
            (self.at_frame + (t - self.at) as f32 * self.rate) as usize
        } else {
            let span = (self.at - self.started).max(1) as f32;
            (self.at_frame * t.saturating_sub(self.started) as f32 / span) as usize
        }
    }
}

/// How one unit looks.
#[derive(Clone, Debug)]
struct Look {
    kind: usize,
    owner: u8,
    /// Where it was at the last update, in world pixels.
    pos: (f32, f32),
    facing: usize,
    /// The facing it's turning toward, an octant a tick.
    want: usize,
    /// Walk frames advanced, by distance.
    phase: f32,
    /// Ticks it's stood still.
    still: u32,
    /// Its smoothed velocity, pixels a tick.
    vel: (f32, f32),
    act: Option<Act>,
    /// Ticks into its work, while it works.
    work: Option<u64>,
    /// Ticks of its life, for its wing beats.
    beat: u64,
    /// When the newest attack it's been seen starting started.
    swung: Option<u64>,
    /// When the newest cast it's been seen starting started.
    cast: Option<u64>,
    /// Whether it was on its way to build: a worker used up by its building goes without
    /// dying.
    builder: bool,
    /// The transformation it's going through, if any.
    morph: Option<Morph>,
    /// Whether it's invisible, and when it last turned so or back.
    hid: bool,
    turned: Option<u64>,
}

/// Where a unit was seen to turn invisible, for a player who can't see it any more: its
/// picture as it was, left where it was while the veil comes down over it, so nothing tells
/// where the unit went from there.
#[derive(Clone, Debug)]
struct Vanished {
    unit: u32,
    frame: &'static Frame,
    table: usize,
    pos: (f32, f32),
    at: u64,
}

/// How many ticks the veil takes to come down over a unit turning invisible, and to lift off
/// one that's seen again: quicker, since it's striking.
const VEIL_FALLS: u64 = 12;
const VEIL_LIFTS: u64 = 7;

impl Look {
    /// Use the incoming form's colours and shadow footprint for the second half of a drawn change.
    fn drawn_kind(&self) -> usize {
        match &self.morph {
            Some(Morph { how: Change::Ground { .. }, into, done, total, .. }) if *done >= total.div_ceil(2) => *into,
            _ => self.kind,
        }
    }

    /// How much of it the veil covers, from its top: 0 for none and 1 for all of it.
    fn veil(&self, clock: u64) -> f32 {
        let t = self.turned.map_or(u64::MAX, |t| clock.saturating_sub(t).saturating_add(1));
        if self.hid { (t as f32 / VEIL_FALLS as f32).min(1.0) } else { 1.0 - (t as f32 / VEIL_LIFTS as f32).min(1.0) }
    }
}

/// A unit turning into another kind, as drawn: as far through as the sim is.
#[derive(Clone, Debug)]
struct Morph {
    /// The kind it's turning into, and the facing it was worked out for.
    into: usize,
    facing: usize,
    /// Ticks done, of how many.
    done: u32,
    total: u32,
    how: Change,
}

/// How a transformation is drawn.
#[derive(Clone, Debug)]
enum Change {
    /// Landing runs backwards for take-off.
    Flight { up: bool },
    /// The sprite that owns the shared clip, and which direction to play it.
    Ground { sprite: usize, reverse: bool },
    /// Any other: the pixel-effect whirl, the old form's picture's pixels paired with the new
    /// form's, each in its colours (`transform`).
    Whirl(Vec<(Pixel, Pixel)>),
}

/// A unit that's died, where it died.
#[derive(Clone, Debug)]
struct Body {
    kind: usize,
    owner: u8,
    pos: (f32, f32),
    facing: usize,
    died: u64,
    remove_at: u64,
}

/// A projectile in the air, as drawn.
#[derive(Clone, Debug)]
struct ShotArt {
    projectile: usize,
    flame: Option<Flame>,
    table: usize,
    /// Where it left, on the ground, and how high above that.
    start: (f32, f32),
    lift: f32,
    /// Where it's aimed, on the ground: its target, as it moves, and for a burst's, somewhere
    /// in its spread (`scatter`).
    aim: (f32, f32),
    scatter: (f32, f32),
    /// Signed correction to the projectile sheet's default strike height.
    rise: f32,
    launched: u64,
    arrives: u64,
    /// Whether mana, and health, was paid for it: it leaves a trail.
    paid: [bool; 2],
}

/// A projectile's key: who threw it, when, at what, and which of its attack's it is.
type ShotKey = (u32, u64, Target, u32);

/// A beam (the raptor's eye beam), as drawn: a line from where it left to its target, held
/// a while, then fading (design/sprite-format.md).
#[derive(Clone, Debug)]
struct BeamArt {
    projectile: usize,
    table: usize,
    /// Where it left, on the ground, and how high above that.
    start: (f32, f32),
    lift: f32,
    /// Its target's spot, as it moves.
    aim: (f32, f32),
    /// Signed correction to the beam's default strike height.
    rise: f32,
    launched: u64,
}

/// A projectile's impact, playing where it landed: its spot on the ground, and how much
/// higher than there its impact sprite plays.
#[derive(Clone, Debug)]
struct Hit {
    projectile: usize,
    flame: Option<Flame>,
    table: usize,
    at: (f32, f32),
    rise: f32,
    started: u64,
}

/// The units of a match as drawn: how each looks, its colours, the dead, and the projectiles
/// and their impacts.
pub struct MatchArt {
    set: &'static SpriteSet,
    shadows: shadows::Shadows,
    palette: Palette,
    /// The map's art, if it has any (`map_art`): the look chosen when the match began.
    ground: Option<Arc<MapArt>>,
    /// The colourings a matter patch is drawn in over the map's art: as drawn, and run dry.
    patch: [usize; 2],
    patch_contacts: OnceLock<[(i32, i32); 8]>,
    /// By world unit kind.
    kinds: Vec<KindArt>,
    targets: targets::Targets,
    pub(crate) buildings: buildings::Buildings,
    /// Each colouring: atlas index to palette index.
    tables: Vec<[Index; 256]>,
    projectiles: Vec<Projectile>,
    looks: BTreeMap<u32, Look>,
    bodies: Vec<Body>,
    vanished: Vec<Vanished>,
    shots: BTreeMap<ShotKey, ShotArt>,
    hits: Vec<Hit>,
    /// Beams showing, by who fired them, when, and at what.
    beams: BTreeMap<(u32, u64, Target), BeamArt>,
    /// Units lost so far, by player.
    lost: BTreeMap<u8, u32>,
    /// The game's tick at the last update.
    tick: u64,
}

fn px(p: Pos) -> (f32, f32) {
    (p.x as f32 / SUB as f32, p.y as f32 / SUB as f32)
}

/// The facing nearest a heading, unless the heading is still close to the current one (as in
/// the sprite demo): 0 is south, clockwise on screen.
fn facing_toward(v: (f32, f32), current: usize) -> usize {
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

/// The facing from one point toward another, as the sim times attacks by it
/// (`autorts_sim::art::facing`), the west side as the east side's twin.
fn facing_to(from: Pos, to: Pos) -> usize {
    let (dx, dy) = ((to.x - from.x) as i64, (to.y - from.y) as i64);
    let drawn = autorts_sim::art::facing(dx, dy);
    if dx < 0 && (1..=3).contains(&drawn) { 8 - drawn } else { drawn }
}

/// A facing's drawn twin: S, SE, E, NE or N, as the manifests list them.
fn drawn(facing: usize) -> usize {
    if facing > 4 { 8 - facing } else { facing }
}

/// The frame `t` ticks into an animation at the art's rate.
fn act_frame(t: u64) -> usize {
    (t * ACT_FPS / TICKS_PER_SECOND as u64) as usize
}

/// An attack's frames, by facing, on the ground or in the air.
fn attack_frames(s: &UnitSprites, air: bool, kind: AttackType) -> &[Vec<Frame>; 8] {
    match (kind, air) {
        (AttackType::Ranged, false) => &s.attack,
        (AttackType::Melee, false) => &s.melee,
        (AttackType::Special, false) => &s.special,
        (AttackType::Ranged, true) => &s.air_attack,
        (AttackType::Melee, true) => &s.air_melee,
        (AttackType::Special, true) => &s.air_special,
    }
}

/// Where something that can be attacked is.
fn spot(g: &Game, t: Target) -> Option<Pos> {
    match t {
        Target::Unit(id) => g.world.unit(id).map(|u| u.pos),
        Target::Building(id) => g.building(id).map(|b| {
            let k = &g.building_kinds[b.kind];
            Pos::new((b.x * TILE_PX + k.w * TILE_PX / 2) * SUB, (b.y * TILE_PX + k.h * TILE_PX / 2) * SUB)
        }),
    }
}

/// The middle of a tile rectangle.
fn middle((x, y, w, h): (i32, i32, i32, i32)) -> Pos {
    Pos::new((x * TILE_PX + w * TILE_PX / 2) * SUB, (y * TILE_PX + h * TILE_PX / 2) * SUB)
}

// ---- Colours ----

/// sRGB to CIE Lab (D65).
fn lab(c: [u8; 3]) -> [f32; 3] {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v > 0.04045 { ((v + 0.055) / 1.055).powf(2.4) } else { v / 12.92 }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// The colours every match draws units in, worked out once from the art: the palette's
/// layout, the entries built for the skins, and what a shade can be matched to.
struct Colours {
    /// The atlas's colours, as drawn.
    atlas: [[u8; 3]; 256],
    /// Where the team bands start: the first side's, then the second's.
    band: usize,
    /// The team region: its first atlas index and its shades.
    team: (usize, Vec<f32>),
    /// Optional light ramps in the match palette, one per side, independent of the skins.
    glow: Option<[usize; 2]>,
    /// Where the skins' entries start, and their colours.
    first_skin: usize,
    skins: Vec<[u8; 3]>,
    /// Every palette entry a shade can be matched to, with its colour in Lab: the game's own
    /// (but those a match colours by side), the art's kept colours, and the skins' entries.
    choices: Vec<(Index, [f32; 3])>,
}

/// The game's own entries that a match sets to each side's team colour.
const BY_SIDE: [Index; 6] = [palette::UNIT_1, palette::UNIT_2, palette::BUILDING_1, palette::BUILDING_2, palette::BUILDING_1_LIGHT, palette::BUILDING_2_LIGHT];

fn colours() -> &'static Colours {
    static C: OnceLock<Colours> = OnceLock::new();
    C.get_or_init(|| Colours::new(SpriteSet::shared()))
}

impl Colours {
    fn new(set: &SpriteSet) -> Colours {
        let mut pal = Palette::debug();
        set.set_palette(&mut pal);
        let mut atlas = [[0u8; 3]; 256];
        for (i, c) in atlas.iter_mut().enumerate() {
            *c = pal.rgb(i as Index);
        }
        // After the kept colours come both team bands, then both light ramps if present.
        // Only the remaining slots are available to the skin colour matcher.
        let band = set.regions.iter().map(|r| r.first as usize)
            .chain(set.glow.into_iter().flatten().map(usize::from)).min().unwrap_or(256);
        let team = set.regions.iter().find(|r| r.part == Part::Team).map(|r| (r.first as usize, r.shades.clone())).unwrap_or((band, Vec::new()));
        let after_bands = band + 2 * team.1.len();
        let glow = set.glow.map(|_| [after_bands, after_bands + colors::GLOW_LEN]);
        let first_skin = glow.map_or(after_bands, |[_, second]| second + colors::GLOW_LEN).min(256);
        let counts = set.palette_counts();
        let sets = set.skin_sets();
        // The entries that are always there to match a shade to: the game's own, but those a
        // match colours by side, and the art's kept colours.
        let mut choices: Vec<(Index, [f32; 3])> = Vec::new();
        for (i, c) in atlas.iter().enumerate().take(band) {
            let varies = (palette::PLAYER_BAND as usize..palette::PLAYER_BAND as usize + 8).contains(&i)
                || BY_SIDE.contains(&(i as Index))
                || [palette::GROUND, palette::GROUND_SHADE].contains(&(i as Index));
            if !varies {
                choices.push((i as Index, lab(*c)));
            }
        }
        // What the skins' entries are built from: each part of each skin set, as drawn and in
        // each skin worn on it, a group of shades weighted by how much the atlas uses each,
        // every group weighing the same (the dinosaurs' few pictures as much as the beetles'
        // many).
        let mut groups: Vec<Vec<([u8; 3], f32)>> = Vec::new();
        for r in set.regions.iter().filter(|r| r.part != Part::Team) {
            let top = r.shades.iter().copied().fold(1.0, f32::max);
            let entries = || (r.first as usize..r.first as usize + r.shades.len()).zip(&r.shades);
            for choice in std::iter::once(None).chain(colors::worn_on(r.part == Part::Main).map(Some)) {
                for k in 1..=sets.iter().copied().max().unwrap_or(0) {
                    let total: f32 = entries().filter(|(i, _)| sets[*i] == k).map(|(i, _)| counts[i] as f32).sum::<f32>().max(1.0);
                    let group = entries().filter(|(i, _)| sets[*i] == k).map(|(i, &t)| (choice.map_or(atlas[i], |c| colors::shade(c, t, top)), counts[i] as f32 / total));
                    groups.push(group.collect());
                }
            }
        }
        let skins = fitted(&groups, &choices.iter().map(|c| c.1).collect::<Vec<_>>(), 256 - first_skin);
        for (j, c) in skins.iter().enumerate() {
            choices.push(((first_skin + j) as Index, lab(*c)));
        }
        Colours { atlas, band, team, glow, first_skin, skins, choices }
    }

    /// The palette entry nearest a colour.
    fn nearest(&self, c: [u8; 3]) -> Index {
        let l = lab(c);
        self.choices.iter().min_by(|a, b| d2(a.1, l).total_cmp(&d2(b.1, l))).map_or(0, |(i, _)| *i)
    }

    /// The colour of the entry a colour is matched to.
    #[cfg(test)]
    fn color_of(&self, i: Index) -> [u8; 3] {
        let i = i as usize;
        if i >= self.first_skin { self.skins[i - self.first_skin] } else { self.atlas[i] }
    }

    /// The exact team colours live outside the nearest-colour lookup used for skins.
    fn paint_team(&self, pal: &mut Palette, side: usize, team: [u8; 3]) {
        for (k, shade) in self.band(team).into_iter().enumerate() {
            pal.set((self.band + side * self.team.1.len() + k) as Index, shade);
        }
        if let Some(starts) = self.glow {
            let ramp = colors::team_glow(team).expect("match team has a light ramp");
            for (k, rgb) in ramp.into_iter().enumerate() {
                pal.set((starts[side] + k) as Index, rgb);
            }
        }
    }

    /// A team band's shades in a colour.
    fn band(&self, c: [u8; 3]) -> Vec<[u8; 3]> {
        let top = self.team.1.iter().copied().fold(1.0, f32::max);
        self.team.1.iter().map(|&t| colors::shade(c, t, top)).collect()
    }
}

/// How many times the skins' entries are fitted, the ones that came out worst weighing more
/// each time.
const FITS: usize = 60;

/// `k` colours for the groups' shades (a skin on a part of a set, each), so that the group
/// drawn farthest from its own shades is as near as can be: fitted over and over, each group
/// weighing more by how far off it came out, and the best of the fits kept. One fit alone
/// serves the most shades and leaves a group unlike the others far off: with fifteen palettes
/// the dinosaurs' second colour as drawn came out 5.6 off (`skins_are_drawn_near_their_own_shades`
/// asks for under 4). `kept` are the colours there already are to match to.
fn fitted(groups: &[Vec<([u8; 3], f32)>], kept: &[[f32; 3]], k: usize) -> Vec<[u8; 3]> {
    let labs: Vec<Vec<([f32; 3], f32)>> = groups.iter().map(|g| g.iter().map(|(c, w)| (lab(*c), *w)).collect()).collect();
    let mut weights = vec![1.0f32; groups.len()];
    let mut best: (f32, Vec<[u8; 3]>) = (f32::MAX, Vec::new());
    for pass in 0..FITS {
        let cands: Vec<([u8; 3], f32)> = groups.iter().zip(&weights).flat_map(|(g, w)| g.iter().map(move |(c, n)| (*c, n * w))).collect();
        let skins = kmeans(&cands, k, kept);
        let all: Vec<[f32; 3]> = kept.iter().copied().chain(skins.iter().map(|c| lab(*c))).collect();
        let off: Vec<f32> = labs.iter().map(|g| g.iter().map(|(l, n)| n * all.iter().map(|a| d2(*a, *l)).fold(f32::MAX, f32::min).sqrt()).sum()).collect();
        let worst = off.iter().copied().fold(0.0, f32::max);
        let mean = off.iter().sum::<f32>() / off.len().max(1) as f32;
        if worst < best.0 {
            best = (worst, skins);
        }
        // Ease off as the fit settles. With five sets, constant steps can swing
        // between ramps and drop a midtone even when the average error is small.
        let step = 0.5 / (8.0 + pass as f32);
        for (w, o) in weights.iter_mut().zip(&off) {
            *w *= (o / mean.max(1e-6)).max(0.25).powf(step);
        }
    }
    best.1
}

/// Weighted k-means in Lab: `k` colours that the candidates' shades are near, weighted by how
/// much each is used (as `art-tests/palette-nearest/nearest.py` built them for the comparison
/// Henry saw). Seeded deterministically: the most used, then each time the candidate that
/// weighs most for its distance from those chosen.
///
/// `kept` are colours there already are, which stay where they are: a shade nearer one of them
/// than any of the `k` is served by it, and pulls on none.
fn kmeans(cands: &[([u8; 3], f32)], k: usize, kept: &[[f32; 3]]) -> Vec<[u8; 3]> {
    if k == 0 || cands.is_empty() {
        return Vec::new();
    }
    let labs: Vec<[f32; 3]> = cands.iter().map(|(c, _)| lab(*c)).collect();
    let w: Vec<f32> = cands.iter().map(|c| c.1).collect();
    // How far each shade is from the nearest kept colour, squared.
    let served: Vec<f32> = labs.iter().map(|&l| kept.iter().map(|&c| d2(c, l)).fold(f32::MAX, f32::min)).collect();
    let mut away = served.clone();
    let mut centers: Vec<[f32; 3]> = Vec::new();
    while centers.len() < k {
        let score = |i: usize| w[i].max(1e-6) * away[i];
        let best = (0..cands.len()).max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap();
        if score(best) <= 0.0 {
            break;
        }
        centers.push(labs[best]);
        for (a, &l) in away.iter_mut().zip(&labs) {
            *a = a.min(d2(labs[best], l));
        }
    }
    // The centre each shade goes to, or none where a kept colour is nearer.
    let mut assign: Vec<Option<usize>> = vec![None; cands.len()];
    for _ in 0..60 {
        let mut moved = false;
        for (i, a) in assign.iter_mut().enumerate() {
            let near = (0..centers.len()).map(|c| (c, d2(centers[c], labs[i]))).min_by(|a, b| a.1.total_cmp(&b.1));
            let to = near.filter(|n| n.1 < served[i]).map(|n| n.0);
            moved |= *a != to;
            *a = to;
        }
        if !moved {
            break;
        }
        for (c, center) in centers.iter_mut().enumerate() {
            let (mut sum, mut total) = ([0.0f32; 3], 0.0f32);
            for i in (0..cands.len()).filter(|&i| assign[i] == Some(c)) {
                for (s, l) in sum.iter_mut().zip(labs[i]) {
                    *s += l * w[i];
                }
                total += w[i];
            }
            if total > 0.0 {
                *center = sum.map(|s| s / total);
            }
        }
    }
    // Back to RGB: each cluster's members' weighted mean, or the nearest candidate's for an
    // empty one.
    (0..centers.len())
        .map(|c| {
            let (mut sum, mut total) = ([0.0f32; 3], 0.0f32);
            for i in (0..cands.len()).filter(|&i| assign[i] == Some(c)) {
                for (s, v) in sum.iter_mut().zip(cands[i].0) {
                    *s += v as f32 * w[i];
                }
                total += w[i];
            }
            if total > 0.0 {
                sum.map(|s| (s / total).round().clamp(0.0, 255.0) as u8)
            } else {
                let near = (0..labs.len()).min_by(|&a, &b| d2(labs[a], centers[c]).total_cmp(&d2(labs[b], centers[c]))).unwrap();
                cands[near].0
            }
        })
        .collect()
}

impl MatchArt {
    /// The art for a match: each kind of unit's sprite and colourings, and how its units look
    /// now.
    pub fn new(g: &Game) -> MatchArt {
        g.combat_events.watch();
        let set = SpriteSet::shared();
        let c = colours();
        // Each side's team colour.
        let chosen = |id: u8| -> Option<[u8; 3]> {
            let p = g.players.iter().find(|p| p.id == id)?;
            let name = g.factions.get(p.faction)?.faction.team_color.as_deref()?;
            colors::TEAM.iter().find(|(t, _)| *t == name).map(|(_, c)| *c)
        };
        let (red, blue) = (colors::TEAM[0].1, colors::TEAM[1].1);
        let first = chosen(1).unwrap_or(red);
        let mut second = chosen(2).unwrap_or(blue);
        if second == first {
            second = if first == blue { red } else { blue };
        }
        let teams = [first, second];
        let mut pal = Palette::debug();
        for i in FIRST_INDEX..256 {
            pal.set(i as Index, c.atlas[i]);
        }
        for (side, team) in teams.iter().enumerate() {
            c.paint_team(&mut pal, side, *team);
            let dark = team.map(|v| (v as f32 * 0.64).round() as u8);
            let light = team.map(|v| (v as f32 + (255.0 - v as f32) * 0.45).round() as u8);
            pal.set(BY_SIDE[side], *team);
            pal.set(BY_SIDE[2 + side], dark);
            pal.set(BY_SIDE[4 + side], light);
            transform::set_glow(&mut pal, side, *team);
        }
        for (j, s) in c.skins.iter().enumerate() {
            pal.set((c.first_skin + j) as Index, *s);
        }
        // Each kind's sprite, and its colouring on each side, by its skins.
        let mut tables: Vec<[Index; 256]> = Vec::new();
        let mut made: BTreeMap<Colouring, usize> = BTreeMap::new();
        let mut kinds = Vec::new();
        for (k, wk) in g.world.kinds.iter().enumerate() {
            let ck = &g.combat_kinds[k];
            let def = g.units.get(k).and_then(|u| g.factions.get(u.faction)).and_then(|f| f.units.iter().find(|d| d.id == wk.id));
            let skins = (colors::skin_rgb(def.and_then(|d| d.skin.as_deref())), colors::skin_rgb(def.and_then(|d| d.skin2.as_deref())));
            let name = ck.form.trim_end_matches("_air");
            let sprite = set.units.iter().position(|s| s.name == name).unwrap_or(0);
            let mut table = [0; 2];
            for (side, slot) in table.iter_mut().enumerate() {
                *slot = *made.entry((skins.0, skins.1, side)).or_insert_with(|| {
                    tables.push(colouring(set, c, side, skins.0, skins.1));
                    tables.len() - 1
                });
            }
            let s = &set.units[sprite];
            // As wide as its standing pictures, or its flying ones for a flier that never lands.
            let w = if s.walks() { s.stand.iter().map(|f| f.w as f32).sum::<f32>() / 8.0 } else { s.fly.iter().filter_map(|f| f.first()).map(|f| f.w as f32).sum::<f32>() / 8.0 };
            let rx = ((0.4 * w).round() as i32).max(wk.radius / SUB + 2);
            kinds.push(KindArt { sprite, air: ck.flies, table, ring: (rx, rx / 2 + 1) });
        }
        let projectiles = projectiles(set);
        shadows::set_palette(&mut pal);
        let ground = MapArt::of(&g.world.map).filter(|a| a.fits(&g.world.map));
        if let Some(a) = &ground {
            a.set_palette(&mut pal);
        }
        // A matter patch as drawn, and one run dry: every shade greyed and dimmed.
        let drawn = *made.entry((None, None, 0)).or_insert_with(|| {
            tables.push(colouring(set, c, 0, None, None));
            tables.len() - 1
        });
        let dry = std::array::from_fn(|i| {
            let [r, g, b] = c.atlas[i];
            let grey = 0.3 * r as f32 + 0.59 * g as f32 + 0.11 * b as f32;
            if i < FIRST_INDEX { i as Index } else { c.nearest([r, g, b].map(|v| (0.62 * (0.25 * v as f32 + 0.75 * grey)).round() as u8)) }
        });
        tables.push(dry);
        let patch = [drawn, tables.len() - 1];
        let mut art = MatchArt {
            set,
            shadows: shadows::Shadows::on(ground.is_some()),
            palette: pal,
            ground,
            patch,
            patch_contacts: OnceLock::new(),
            kinds,
            buildings: buildings::Buildings::new(g),
            targets: targets::Targets::default(),
            tables,
            projectiles,
            looks: BTreeMap::new(),
            bodies: Vec::new(),
            vanished: Vec::new(),
            shots: BTreeMap::new(),
            hits: Vec::new(),
            beams: BTreeMap::new(),
            lost: g.players.iter().map(|p| (p.id, p.lost)).collect(),
            tick: g.world.tick,
        };
        for u in &g.world.units {
            let swung = g.fighters.get(&u.id).and_then(|f| f.swings.iter().map(|s| s.started).max());
            art.looks.insert(u.id, Look::new(u.kind, u.owner, px(u.pos), swung));
        }
        art
    }

    /// The palette a match is drawn in.
    pub fn palette(&self) -> Palette {
        self.palette.clone()
    }

    /// The colours a kind of unit is drawn in on its owner's side: each of the sprites'
    /// indexes to the match palette's. (They're the same for any sprite, so a unit's can show
    /// another sprite as the unit would look in it.)
    pub fn table_of(&self, kind: usize, owner: u8) -> &[Index; 256] {
        &self.tables[self.kinds[kind].table[side(owner)]]
    }

    /// The map's art, if the match is drawn on any.
    pub fn ground(&self) -> Option<&MapArt> {
        self.ground.as_deref()
    }

    /// Over the map's art, the matter patches: each an outcrop standing on its tile's bottom
    /// edge, a dry one greyed, over the shadows they cast as the units do. (Without art
    /// they're the map's flat tiles.)
    pub fn draw_patches(&self, fb: &mut Framebuffer, g: &Game, cam: Camera) {
        let (Some(_), Some(f)) = (&self.ground, self.set.prop("patch")) else { return };
        let tiles = || g.nodes.iter().filter(|n| n.resource == Resource::Matter).flat_map(|n| {
            let (x, y, w, h) = n.rect;
            (y..y + h).flat_map(move |ty| (x..x + w).map(move |tx| (tx, ty, n.remaining_milli == 0)))
        });
        self.shadows.draw_standing(fb, self.set, &g.world.map, cam, f, tiles().map(|(tx, ty, _)| crate::view::patch_foot(tx, ty)));
        for (tx, ty, dry) in tiles() {
            let (left, top) = crate::view::patch_at(f, tx, ty);
            self.blit(fb, f, left - cam.x, top - cam.y, self.patch[dry as usize]);
        }
    }

    /// The tick what's shown was made in: the game's tick has moved on past it.
    fn clock(&self) -> u64 {
        self.tick.saturating_sub(1)
    }

    /// Catches up with the game: how each unit looks after the ticks since the last update.
    pub fn update(&mut self, g: &Game) {
        let now = g.world.tick;
        if now <= self.tick {
            return;
        }
        let n = (now - self.tick) as u32;
        self.tick = now;
        self.buildings.advance(g, n);
        let clock = self.clock();
        let set = self.set;
        let mut alive = BTreeSet::new();
        let mut vanishing = Vec::new();
        for u in &g.world.units {
            alive.insert(u.id);
            let ka = &self.kinds[u.kind];
            let s = &set.units[ka.sprite];
            let p = px(u.pos);
            let fresh = !self.looks.contains_key(&u.id);
            let l = self.looks.entry(u.id).or_insert_with(|| Look::new(u.kind, u.owner, p, None));
            (l.kind, l.owner) = (u.kind, u.owner);
            let hid = g.invisible(u.id);
            if hid != l.hid {
                (l.hid, l.turned) = (hid, (!fresh).then_some(clock));
                if hid && !fresh && !u.hidden {
                    vanishing.push(u.id);
                }
            }
            let d = (p.0 - l.pos.0, p.1 - l.pos.1);
            l.pos = p;
            l.beat = l.beat.wrapping_add(n as u64);
            if u.hidden {
                (l.act, l.work, l.still) = (None, None, STAND_AFTER);
                continue;
            }
            let nf = n as f32;
            l.vel = (0.5 * l.vel.0 + 0.5 * d.0 / nf, 0.5 * l.vel.1 + 0.5 * d.1 / nf);
            let speed = (g.world.kinds[u.kind].speed as f32 / SUB as f32).max(0.01);
            let moved = d.0.hypot(d.1);
            // Being pushed while standing isn't walking.
            let walking = !fresh && u.is_moving() && moved / nf > 0.25 * speed;
            l.act = l.act.filter(|a| a.frame(clock) < attack_frames(s, ka.air, a.kind)[l.facing].len());
            let task = g.tasks.get(&u.id);
            l.builder = matches!(task, Some(Task::Build { .. }));
            let fighter = g.fighters.get(&u.id);
            if walking {
                l.still = 0;
                l.work = None;
                // A walk cuts an attack or a cast short once its strike frame has shown. (It
                // can't walk before: it stands still till its hit lands, its shot leaves or
                // its cast takes effect, 2026-12-20.)
                if l.act.is_some_and(|a| a.at < clock) {
                    l.act = None;
                }
                if l.vel.0.hypot(l.vel.1) > 0.3 * speed {
                    l.want = facing_toward(l.vel, l.want);
                }
            } else {
                l.still = l.still.saturating_add(n);
            }
            for _ in 0..n.min(4) {
                l.facing = turn_one(l.facing, l.want);
            }
            // An attack the sim has started since: it turns to its target and plays, reaching its
            // launch frame as its first projectile leaves (a burst or pairs is a swing for each).
            let newest = fighter.and_then(|f| f.swings.iter().filter(|sw| l.swung.is_none_or(|t| sw.started > t)).max_by_key(|sw| (sw.started, std::cmp::Reverse(sw.at))));
            if let Some(sw) = newest {
                l.swung = Some(sw.started);
                let a = &g.combat_kinds[sw.kind].attacks[sw.attack];
                if let Some(to) = spot(g, sw.target) {
                    l.facing = facing_to(u.pos, to);
                    l.want = l.facing;
                }
                l.act = Some(Act::new(a, sw.started, sw.at, l.facing));
                l.work = None;
            }
            // A cast the sim has started since (once any attack before it has struck): it
            // turns to what it's cast at and plays its cast's animation at the animation's own
            // speed, reaching its frame as the cast takes effect.
            let casting = fighter.and_then(|f| f.casting.as_ref()).filter(|c| c.started <= clock && l.cast.is_none_or(|t| c.started > t));
            if let Some(c) = casting {
                l.cast = Some(c.started);
                let to = match c.target {
                    CastTarget::Myself => None,
                    CastTarget::Unit(id) => spot(g, Target::Unit(id)),
                    CastTarget::Building(id) => spot(g, Target::Building(id)),
                    CastTarget::Point(p) => Some(p),
                };
                if let Some(to) = to.filter(|&to| to != u.pos) {
                    l.facing = facing_to(u.pos, to);
                    l.want = l.facing;
                }
                let art = g.combat_kinds[u.kind].abilities.get(c.ability).and_then(|a| a.cast.as_ref()).map(|(_, sw)| sw);
                let rate = art.map_or(ACT_FPS, |s| s.fps as u64) as f32 / TICKS_PER_SECOND as f32;
                let at_frame = art.map_or(0.0, |s| s.at[drawn(l.facing)] as f32);
                l.act = Some(Act { kind: c.anim, started: c.started, at: c.at, at_frame, rate });
                l.work = None;
            }
            // Healing: a channel, not a cast. Standing by what it heals, it plays its special
            // animation over and over (*Claude's rule*, design/cards.md M7).
            let patient = fighter.and_then(|f| f.healing).filter(|_| !walking && !u.is_moving() && l.act.is_none());
            if let Some(p) = patient
                && let Some(to) = spot(g, Target::Unit(p))
            {
                if to != u.pos {
                    l.facing = facing_to(u.pos, to);
                    l.want = l.facing;
                }
                let form = autorts_sim::art::forms().iter().find(|f| f.name == g.combat_kinds[u.kind].form);
                let rate = form.and_then(|f| f.special.as_ref()).map_or(ACT_FPS, |sw| sw.fps as u64) as f32 / TICKS_PER_SECOND as f32;
                l.act = Some(Act { kind: AttackType::Special, started: clock, at: clock, at_frame: 0.0, rate });
                l.work = None;
            }
            // Work, looped while it gathers or builds, facing what it works on.
            let works_on = match task {
                Some(Task::Gather { node: Some(nd), phase: GatherPhase::Working { .. } | GatherPhase::Harvesting, .. }) => g.nodes.get(*nd).map(|n| middle(n.rect)),
                Some(Task::Constructing { building }) => spot(g, Target::Building(*building)),
                _ => None,
            };
            match works_on.filter(|_| !walking && l.act.is_none()) {
                Some(at) => {
                    l.work = Some(l.work.map_or(0, |t| t + n as u64));
                    if at != u.pos {
                        l.want = facing_to(u.pos, at);
                    }
                }
                None => l.work = None,
            }
            // A transformation: how far through, and how it's drawn, worked out again if it
            // turns.
            l.morph = fighter.and_then(|f| f.morph).map(|(into, left)| {
                let total = g.morph_ticks(u.kind, into).max(1);
                let done = total.saturating_sub(left);
                match l.morph.take() {
                    Some(m) if m.into == into && m.facing == l.facing => Morph { done, total, ..m },
                    _ => Morph { into, facing: l.facing, done, total, how: change(set, &self.kinds, &self.tables, u.kind, into, l.facing, side(u.owner)) },
                }
            });
            // A frame per side-on stride, as the sprite demo walks (Henry's pick there).
            if l.still == 0 {
                l.phase += moved / s.stride[2].max(0.1);
            } else if l.still >= STAND_AFTER {
                l.phase = 0.0;
            }
        }
        // The units gone since: as many of each side's as it lost died where they were; the
        // rest (workers used up by their buildings) just go.
        let gone: Vec<u32> = self.looks.keys().filter(|id| !alive.contains(id)).copied().collect();
        let mut gone: Vec<Look> = gone.iter().filter_map(|id| self.looks.remove(id)).collect();
        gone.sort_by_key(|l| l.builder);
        for p in &g.players {
            let before = self.lost.insert(p.id, p.lost).unwrap_or(p.lost);
            let mut died = p.lost.saturating_sub(before);
            for l in gone.iter().filter(|l| l.owner == p.id) {
                if died == 0 {
                    break;
                }
                died -= 1;
                let s = &set.units[self.kinds[l.kind].sprite];
                let len = s.death[l.facing].len().max(s.air_death[l.facing].len()) as u64;
                let remove_at = clock + len * TICKS_PER_SECOND as u64 / ACT_FPS + BODY_LIES;
                self.bodies.push(Body {
                    kind: l.kind, owner: l.owner, pos: l.pos, facing: l.facing, died: clock, remove_at,
                });
            }
        }
        self.bodies.retain(|b| clock < b.remove_at);
        for id in vanishing {
            let l = &self.looks[&id];
            let v = Vanished { unit: id, frame: self.frame(l), table: self.kinds[l.drawn_kind()].table[side(l.owner)], pos: l.pos, at: clock };
            self.vanished.push(v);
        }
        self.vanished.retain(|v| clock < v.at + VEIL_FALLS);
        self.update_shots(g);
    }

    /// Where a new projectile or beam leaves from: its thrower's colouring, and the place its
    /// art launches its `shot`-th projectile from (a burst's two by turns, pairs' two at each
    /// launch frame), on the ground and how high above it. A thrower that launches on its
    /// attack's first frame starts its attack now.
    fn launch(&mut self, unit: u32, shot: u32, projectile: usize, from: Pos, aim: Pos, launched: u64) -> (usize, (f32, f32), f32) {
        let look = self.looks.get_mut(&unit);
        let (sprite, air, table) = match look.as_ref() {
            Some(l) => (self.kinds[l.kind].sprite, self.kinds[l.kind].air, self.kinds[l.kind].table[side(l.owner)]),
            None => (self.projectiles[projectile].sprite, false, 0),
        };
        let facing = facing_to(from, aim);
        if let Some(l) = look
            && shot == 0
            && l.act.is_none_or(|a| a.at < launched)
        {
            let base = ACT_FPS as f32 / TICKS_PER_SECOND as f32;
            (l.facing, l.want) = (facing, facing);
            l.act = Some(Act { kind: AttackType::Ranged, started: launched, at: launched, at_frame: 0.0, rate: base });
            l.work = None;
        }
        let su = &self.set.units[sprite];
        let places = if air { &su.air_places[facing] } else { &su.places[facing] };
        let la = match places.len() {
            0 => if air { su.air_launch[facing] } else { su.launch[facing] },
            n => places[shot as usize % n],
        };
        let from = px(from);
        (table, (from.0 + la.dx, from.1 + la.dy), la.lift)
    }

    /// How high over its spot a projectile strikes, as its art has it: a straight one's
    /// `strike_height`, a beam's, 0 for a lobbed one.
    fn strike_height(&self, projectile: usize) -> f32 {
        let p = &self.projectiles[projectile];
        p.beam.map(|b| b.2).or_else(|| self.set.units[p.sprite].straight.map(|s| s.2)).unwrap_or(0.0)
    }

    /// Adjust the sprite's strike height to the target pixel. Keep the ground
    /// under a projectile's shadow and the authored offset of its impact art.
    fn aim_at(
        &self, g: &Game, target: Target, projectile: usize, scatter: (f32, f32),
    ) -> Option<((f32, f32), f32)> {
        let (x, y) = self.target_pixel(g, target)?;
        let ground = px(spot(g, target)?).1;
        let rise = ground - y as f32 - self.strike_height(projectile);
        Some(((x as f32 + scatter.0, ground + scatter.1), rise))
    }

    /// Projectiles: each new one leaves from where its thrower's art launches it, and each
    /// gone lands in its impact where it was aimed. Beams: each new one is laid from where its
    /// thrower's art launches it to its target, and follows its target until it's faded.
    fn update_shots(&mut self, g: &Game) {
        let clock = self.clock();
        let mut now: BTreeMap<ShotKey, ShotArt> = BTreeMap::new();
        for s in &g.shots {
            let Target::Unit(id) = s.source else { continue };
            let key = (id, s.launched, s.target, s.shot);
            let mut shot = match self.shots.remove(&key) {
                Some(a) => a,
                None => {
                    let Some(projectile) = self.projectiles.iter().position(|p| p.name == s.projectile) else { continue };
                    let (table, start, lift) = self.launch(id, s.shot, projectile, s.from, s.aim, s.launched);
                    let scatter = scatter(id, s.launched, s.shot, self.projectiles[projectile].spread);
                    let unit = &self.set.units[self.projectiles[projectile].sprite];
                    let rate = self.looks.get(&id).and_then(|l| l.act)
                        .map_or(ACT_FPS as f32 / TICKS_PER_SECOND as f32, |a| a.rate);
                    let flame = Flame::launch(self.set, unit, (start.0, start.1 - lift),
                        (s.arrives - s.launched) as u32, rate, |i| self.tables[table][i as usize]);
                    ShotArt { projectile, flame, table, start, lift, aim: px(s.aim), scatter, rise: 0.0,
                        launched: s.launched, arrives: s.arrives, paid: s.paid }
                }
            };
            if let Some(aim) = self.aim_at(g, s.target, shot.projectile, shot.scatter) {
                (shot.aim, shot.rise) = aim;
            }
            now.insert(key, shot);
        }
        for ((_, _, target, _), mut a) in std::mem::replace(&mut self.shots, now) {
            if clock == a.arrives && let Some(aim) = self.aim_at(g, target, a.projectile, a.scatter) {
                (a.aim, a.rise) = aim;
            }
            self.hits.push(Hit { projectile: a.projectile, flame: a.flame, table: a.table,
                at: a.aim, rise: a.rise, started: a.arrives.min(clock) });
        }
        let mut beams = BTreeMap::new();
        for b in &g.beams {
            let key = (b.unit, b.launched, b.target);
            let mut beam = match self.beams.remove(&key) {
                Some(a) => a,
                None => {
                    let Some(projectile) = self.projectiles.iter().position(|p| p.name == b.projectile) else { continue };
                    let (table, start, lift) = self.launch(b.unit, 0, projectile, b.from, b.aim, b.launched);
                    BeamArt { projectile, table, start, lift, aim: px(b.aim), rise: 0.0, launched: b.launched }
                }
            };
            if let Some(aim) = self.aim_at(g, b.target, beam.projectile, (0.0, 0.0)) {
                (beam.aim, beam.rise) = aim;
            }
            beams.insert(key, beam);
        }
        self.beams = beams;
        self.update_tower_shots(g);
        let (set, projectiles) = (self.set, &self.projectiles);
        self.hits.retain(|h| {
            let s = &set.units[projectiles[h.projectile].sprite];
            hit_frame(s, clock.saturating_sub(h.started)) < s.hit.len()
        });
    }

    /// The frame a unit shows now: while it whirls into another kind, its old form's (where
    /// it can be clicked).
    fn frame(&self, l: &Look) -> &'static Frame {
        let ka = &self.kinds[l.kind];
        let s = &self.set.units[ka.sprite];
        let f = l.facing;
        if let Some(m) = &l.morph {
            let clip = match m.how {
                Change::Flight { up } => Some((&s.land[m.facing], up)),
                Change::Ground { sprite, reverse } => Some((&self.set.units[sprite].transform[m.facing], reverse)),
                Change::Whirl(_) => None,
            };
            if let Some((frames, reverse)) = clip {
                let k = (u64::from(m.done) * frames.len() as u64 / u64::from(m.total)) as usize;
                let k = k.min(frames.len() - 1);
                return &frames[if reverse { frames.len() - 1 - k } else { k }];
            }
        }
        if let Some(a) = &l.act {
            let frames = &attack_frames(s, ka.air, a.kind)[f];
            if let Some(fr) = frames.get(a.frame(self.clock())) {
                return fr;
            }
        }
        if let Some(t) = l.work {
            let w = if ka.air { &s.air_work[f] } else { &s.work[f] };
            if !w.is_empty() {
                let frame = if ka.air { act_frame(t) } else { s.work_frame(t) };
                return &w[frame % w.len()];
            }
        }
        if ka.air && !s.fly[f].is_empty() {
            return &s.fly[f][act_frame(l.beat) % s.fly[f].len()];
        }
        if l.still >= STAND_AFTER || s.walk[f].is_empty() { &s.stand[f] } else { &s.walk[f][l.phase as usize % s.walk[f].len()] }
    }

    /// A body's frame: its death, the last frame held.
    fn body_frame(&self, b: &Body) -> &Frame {
        let ka = &self.kinds[b.kind];
        let s = &self.set.units[ka.sprite];
        let death = if ka.air && !s.air_death[b.facing].is_empty() { &s.air_death[b.facing] } else { &s.death[b.facing] };
        match death.len() {
            0 => &s.stand[b.facing],
            n => &death[act_frame(self.clock().saturating_sub(b.died)).min(n - 1)],
        }
    }

    /// The living unit drawn at a world pixel that a player can see, the frontmost if several.
    pub fn unit_at(&self, g: &Game, wx: i32, wy: i32, player: u8) -> Option<u32> {
        g.world
            .units
            .iter()
            .filter(|u| !u.hidden && (u.owner == player || g.can_see(player, Target::Unit(u.id))))
            .filter_map(|u| {
                let l = self.looks.get(&u.id)?;
                let f = self.frame(l);
                let (x, y) = px(u.pos);
                let (left, top) = ((x - f.ax).round() as i32, (y - f.ay).round() as i32);
                let inside = (left..left + f.w as i32).contains(&wx) && (top..top + f.h as i32).contains(&wy);
                (inside && self.set.pixel(f, (wx - left) as usize, (wy - top) as usize) != 0).then_some(((self.kinds[u.kind].air, u.pos.y, u.id), u.id))
            })
            .max()
            .map(|(_, id)| id)
    }

    fn shadow_pose(&self, l: &Look, at: (f32, f32)) -> shadows::Pose<'_> {
        // The whirl has no single sprite frame. Change silhouettes halfway through.
        let (kind, facing, frame) = match &l.morph {
            Some(Morph { into, facing, done, total, how: Change::Whirl(_) }) => {
                let k = if *done < total.div_ceil(2) { l.kind } else { *into };
                (k, *facing, rest(self.set, &self.kinds, k, *facing))
            }
            Some(m) => (l.drawn_kind(), m.facing, self.frame(l)),
            None => (l.kind, l.facing, self.frame(l)),
        };
        let k = &self.kinds[kind];
        let motion = match &l.morph {
            Some(Morph { how: Change::Flight { .. }, .. }) => shadows::Motion::Landing,
            _ if k.air => shadows::Motion::Flying,
            _ => shadows::Motion::Ground,
        };
        shadows::Pose {
            sprite: &self.set.units[k.sprite], facing, frame, at, motion, jump_height: None, ticks_left: None,
        }
    }

    /// Draws the units, the dead, and the projectiles and their impacts, as a player sees them
    /// (or everything, with `None`): unit shadows, rings under the selected, everything on
    /// the ground back to front, the fliers over it, then the impacts and the projectiles.
    pub fn draw(&self, fb: &mut Framebuffer, g: &Game, cam: Camera, player: Option<u8>, selected: &[u32]) {
        self.draw_selected(fb, g, cam, player, selected, &[]);
    }

    pub(crate) fn draw_selected(
        &self, fb: &mut Framebuffer, g: &Game, cam: Camera, player: Option<u8>, selected: &[u32], buildings: &[u32],
    ) {
        let clock = self.clock();
        let sees_unit = |u: &autorts_sim::world::Unit| !u.hidden && player.is_none_or(|p| u.owner == p || g.can_see(p, Target::Unit(u.id)));
        let sees = |(x, y): (f32, f32)| player.is_none_or(|p| g.visible(p, (x / TILE_PX as f32) as i32, (y / TILE_PX as f32) as i32));
        let shown: Vec<(&autorts_sim::world::Unit, &Look)> = g.world.units.iter().filter(|u| sees_unit(u)).filter_map(|u| Some((u, self.looks.get(&u.id)?))).collect();
        let poses = shown.iter().filter(|(u, _)| !g.invisible(u.id)).map(|(u, l)| self.shadow_pose(l, px(u.pos)));
        let bodies = self.bodies.iter().filter(|b| sees(b.pos));
        let fallen = bodies.clone().map(|b| {
            let k = &self.kinds[b.kind];
            let motion = if k.air { shadows::Motion::Flying } else { shadows::Motion::Ground };
            shadows::Pose {
                sprite: &self.set.units[k.sprite], facing: b.facing, frame: self.body_frame(b), at: b.pos, motion,
                jump_height: None, ticks_left: Some(b.remove_at - clock),
            }
        });
        self.shadows.draw(fb, self.set, &g.world.map, cam, poses.chain(fallen));
        effects::Layer { art: self, game: g, cam, player, fb }.ground(&shown, selected, buildings);
        for (u, _) in shown.iter().filter(|(u, _)| selected.contains(&u.id)) {
            let (rx, ry) = self.kinds[u.kind].ring;
            let (x, y) = (u.pos.x / SUB - cam.x, u.pos.y / SUB - cam.y);
            ellipse(fb, x, y - ry + RING_BELOW, rx, ry);
        }
        let shots: Vec<(&ShotArt, (f32, f32), f32, &Frame)> = self.shots.values().filter(|a| sees(a.aim) || sees(a.start)).map(|a| {
            let (ground, lift, f) = self.place(a, clock);
            (a, ground, lift, f)
        }).collect();
        for (_, (x, y), _, f) in &shots {
            let (rx, ry) = if f.w <= 4 { (f.w as i32 / 2, 0) } else { (5, 2) };
            shadow(fb, x.round() as i32 - cam.x, y.round() as i32 - cam.y, rx, ry, self.ground.is_some());
        }
        // Back to front: the dead under the rest, the fliers over everything on the ground.
        enum Drawn<'a> {
            Unit(&'a autorts_sim::world::Unit, &'a Look),
            Body(&'a Body),
            Vanished(&'a Vanished),
        }
        let mut list: Vec<(i64, Drawn)> = shown.iter().map(|&(u, l)| ((self.kinds[u.kind].air as i64) << 40 | (u.pos.y as i64 + (1 << 30)), Drawn::Unit(u, l))).collect();
        list.extend(bodies.map(|b| (i64::MIN, Drawn::Body(b))));
        let unseen = self.vanished.iter().filter(|v| sees(v.pos) && self.looks.get(&v.unit).is_some_and(|l| l.hid) && !shown.iter().any(|(u, _)| u.id == v.unit));
        list.extend(unseen.map(|v| ((v.pos.1 * SUB as f32) as i64 + (1 << 30), Drawn::Vanished(v))));
        list.sort_by_key(|(d, _)| *d);
        for (_, d) in &list {
            if let Drawn::Unit(u, Look { morph: Some(m @ Morph { how: Change::Whirl(pairs), .. }), .. }) = d
                && !pairs.is_empty()
            {
                let p = px(u.pos);
                let at = |f: &Frame| ((p.0 - f.ax).round() as i32 - cam.x, (p.1 - f.ay).round() as i32 - cam.y);
                let (from, into) = (rest(self.set, &self.kinds, u.kind, m.facing), rest(self.set, &self.kinds, m.into, m.facing));
                transform::draw(fb, pairs, at(from), at(into), p.0 - cam.x as f32, m.done, m.total, &transform::glow(side(u.owner)));
                continue;
            }
            let (pos, f, table, veil) = match d {
                // An invisible unit shows through its veil to its owner and to a detector.
                Drawn::Unit(u, l) => (px(u.pos), self.frame(l), self.kinds[l.drawn_kind()].table[side(u.owner)], Veil { over: l.veil(clock), left: true, beat: clock + u.id as u64 * 11 }),
                Drawn::Body(b) => (b.pos, self.body_frame(b), self.kinds[b.kind].table[side(b.owner)], Veil::default()),
                Drawn::Vanished(v) => (v.pos, v.frame, v.table, Veil { over: (clock - v.at + 1) as f32 / VEIL_FALLS as f32, left: false, beat: 0 }),
            };
            let (left, top) = ((pos.0 - f.ax).round() as i32 - cam.x, (pos.1 - f.ay).round() as i32 - cam.y);
            if let Drawn::Unit(u, l) = d && l.work.is_some() && veil.over == 0.0
                && let Some(tool) = self.set.work_tools.get(&(f.x, f.y)) {
                self.draw_work_tool(fb, g, cam, u, l.facing, table, tool);
            }
            if let Drawn::Body(b) = d && let Some(keep) = body_fade(b.remove_at - clock) {
                self.blit_where(fb, f, left, top, table, keep);
            } else if veil.over > 0.0 {
                self.blit_veiled(fb, f, left, top, table, veil);
            } else {
                self.blit(fb, f, left, top, table);
            }
        }
        // A load of matter or energy over each worker carrying one home.
        for (u, l) in &shown {
            let Some(Task::Gather { node: Some(n), phase: GatherPhase::ToDropoff { .. }, .. }) = g.tasks.get(&u.id) else { continue };
            let f = self.frame(l);
            let (x, top) = (u.pos.x / SUB - cam.x, (u.pos.y as f32 / SUB as f32 - f.ay).round() as i32 - cam.y);
            if top - 6 < 0 || top > VIEW_H {
                continue;
            }
            let c = if g.nodes[*n].resource == Resource::Matter { palette::MATTER } else { palette::ENERGY };
            fb.fill_rect(x - 3, top - 6, 6, 5, palette::UNIT_OUTLINE);
            fb.fill_rect(x - 2, top - 5, 4, 3, c);
        }
        effects::Layer { art: self, game: g, cam, player, fb }.foreground(&shown, selected);
        // Health, over the hurt and the selected, above their pictures standing (or flying).
        for (u, l) in &shown {
            let Some(f) = g.fighter(u.id) else { continue };
            let max = g.max_hp(u.kind);
            if f.hp >= max && !selected.contains(&u.id) {
                continue;
            }
            let ka = &self.kinds[u.kind];
            let s = &self.set.units[ka.sprite];
            let top = if ka.air && !s.fly[l.facing].is_empty() { s.fly[l.facing][0].ay } else { s.stand[l.facing].ay };
            let y = u.pos.y / SUB - top.round() as i32 - 5 - cam.y;
            crate::view::health_bar(fb, u.pos.x / SUB - cam.x, y, 2 * ka.ring.0, f.hp, max);
        }
        for h in self.hits.iter().filter(|h| sees(h.at)) {
            let s = &self.set.units[self.projectiles[h.projectile].sprite];
            let elapsed = clock.saturating_sub(h.started);
            if let Some(flame) = h.flame {
                let y = h.at.1 - self.strike_height(h.projectile) - h.rise;
                flame.tail(fb, cam, (h.at.0, y), elapsed as u32);
            }
            let Some(f) = s.hit.get(hit_frame(s, elapsed)) else { continue };
            self.blit(fb, f, (h.at.0 - f.ax).round() as i32 - cam.x, (h.at.1 - h.rise - f.ay).round() as i32 - cam.y, h.table);
        }
        for (a, (x, y), lift, f) in &shots {
            if let Some(flame) = a.flame {
                let y = a.aim.1 - self.strike_height(a.projectile) - a.rise;
                flame.draw(fb, cam, (a.aim.0, y), clock.saturating_sub(a.launched) as u32);
                continue;
            }
            if a.paid != [false; 2] {
                let (was, up, _) = self.place(a, clock.saturating_sub(1));
                effects::Layer { art: self, game: g, cam, player, fb: &mut *fb }.trail((was.0, was.1 - up), (*x, y - lift), a.paid);
            }
            self.blit(fb, f, (x - f.ax).round() as i32 - cam.x, (y - lift - f.ay).round() as i32 - cam.y, a.table);
        }
        self.buildings.draw_shots(fb, g, cam, player);
        for b in self.beams.values().filter(|b| sees(b.aim) || sees(b.start)) {
            self.draw_beam(fb, b, clock, cam);
        }
    }

    /// Draws a beam (design/sprite-format.md): from where it left to its strike height over its
    /// target's spot, a cross-section laid across each pixel of the
    /// line, down a column for a shallow line and along a row for a steep one. While it holds,
    /// the lit and the flickering cross-sections by turns, and its spark at the end, a frame a
    /// tick; then, while it fades, the fading one. It casts no shadow.
    fn draw_beam(&self, fb: &mut Framebuffer, b: &BeamArt, clock: u64, cam: Camera) {
        let p = &self.projectiles[b.projectile];
        let Some((hold, fade, height)) = p.beam else { return };
        let s = &self.set.units[p.sprite];
        let t = clock.saturating_sub(b.launched);
        let (section, spark) = if t < hold {
            (s.shot.get((t % 2) as usize), s.hit.get((t % 2) as usize))
        } else if t < hold + fade {
            (s.shot.get(2), None)
        } else {
            return;
        };
        let from = (b.start.0.round() as i32 - cam.x, (b.start.1 - b.lift).round() as i32 - cam.y);
        let to = (b.aim.0.round() as i32 - cam.x, (b.aim.1 - height - b.rise).round() as i32 - cam.y);
        if let Some(f) = section {
            // The cross-section: its column through its point, each pixel by how far from it.
            let (col, mid) = (f.ax.round() as usize, f.ay.round() as i32);
            let cells: Vec<(i32, Index)> = (0..f.h).filter(|_| col < f.w).map(|r| (r as i32 - mid, self.set.pixel(f, col, r))).filter(|c| c.1 != 0).collect();
            let steep = (to.1 - from.1).abs() > (to.0 - from.0).abs();
            let table = &self.tables[b.table];
            for (x, y) in line(from, to) {
                for &(off, i) in &cells {
                    let (sx, sy) = if steep { (x + off, y) } else { (x, y + off) };
                    if (0..VIEW_W).contains(&sx) && (0..VIEW_H).contains(&sy) {
                        fb.px[sy as usize * FB_W + sx as usize] = table[i as usize];
                    }
                }
            }
        }
        if let Some(f) = spark {
            self.blit(fb, f, to.0 - f.ax.round() as i32, to.1 - f.ay.round() as i32, b.table);
        }
    }

    /// Where a projectile is: its shadow on the ground, how high above it, and its frame (a
    /// straight one's turn for its heading on screen, a lobbed one's tumble, counted back
    /// from upright as it lands, as the sprite demo turns it). It comes down to its strike
    /// height plus the correction to the visible target pixel.
    fn place(&self, a: &ShotArt, clock: u64) -> ((f32, f32), f32, &Frame) {
        let p = &self.projectiles[a.projectile];
        let s = &self.set.units[p.sprite];
        let span = a.arrives.saturating_sub(a.launched).max(1);
        let u = (clock.saturating_sub(a.launched) as f32 / span as f32).clamp(0.0, 1.0);
        let ground = (a.start.0 + (a.aim.0 - a.start.0) * u, a.start.1 + (a.aim.1 - a.start.1) * u);
        let n = s.shot.len().max(1);
        let (lift, k) = match s.straight {
            Some((_, _, h)) => {
                let top = h + a.rise;
                let (dx, dy) = (a.aim.0 - a.start.0, (a.aim.1 - top) - (a.start.1 - a.lift));
                let turn = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                (a.lift + (top - a.lift) * u, (turn / (360.0 / n as f32)).round() as usize % n)
            }
            None => {
                let back = (a.arrives.saturating_sub(clock).saturating_sub(1) / p.ticks_per_turn.max(1)) as usize % n;
                let k = (n - back) % n;
                (a.lift * (1.0 - u) + a.rise * u + 4.0 * p.apex * u * (1.0 - u), if a.aim.0 < a.start.0 { (n - k) % n } else { k })
            }
        };
        (ground, lift, &s.shot[k.min(s.shot.len().saturating_sub(1))])
    }

    /// Draws a frame with its top-left corner at a screen point, in a colouring, clipped to the
    /// map view.
    fn blit(&self, fb: &mut Framebuffer, f: &Frame, left: i32, top: i32, table: usize) {
        self.blit_where(fb, f, left, top, table, |_, _| true);
    }

    /// Draws a frame under a veil: as `blit` does below the veil's edge, a line of light along
    /// the edge, and over it what the veil leaves of the picture: its rim lit violet, its team
    /// band, every fourth pixel inside, and a sheen that slides across and shows it whole.
    fn blit_veiled(&self, fb: &mut Framebuffer, f: &Frame, left: i32, top: i32, table: usize, veil: Veil) {
        let edge = (veil.over * (f.h as f32 + 2.0)).round() as i32 - 2;
        self.blit_where(fb, f, left, top, table, |_, y| y as i32 > edge + 1);
        let ink = effects::veil_ink();
        let (t, team) = (&self.tables[table], &colours().team);
        let solid = |x: i32, y: i32| (0..f.w as i32).contains(&x) && (0..f.h as i32).contains(&y) && self.set.pixel(f, x as usize, y as usize) != 0;
        for y in 0..f.h as i32 {
            for x in 0..f.w as i32 {
                let (sx, sy) = (left + x, top + y);
                if y > edge + 1 || !solid(x, y) || !(0..VIEW_W).contains(&sx) || !(0..VIEW_H).contains(&sy) {
                    continue;
                }
                if y >= edge && veil.over < 1.0 {
                    fb.set(sx, sy, ink[if y == edge { 2 } else { 3 }]);
                    continue;
                }
                if !veil.left {
                    continue;
                }
                let i = self.set.pixel(f, x as usize, y as usize) as usize;
                let rim = !(solid(x - 1, y) && solid(x + 1, y) && solid(x, y - 1) && solid(x, y + 1));
                let sheen = (x + y - (veil.beat % SHEEN_EVERY) as i32 * 2).rem_euclid(2 * SHEEN_EVERY as i32) < 6;
                if rim {
                    fb.set(sx, sy, ink[if sheen { 3 } else { 1 }]);
                } else if sheen || (team.0..team.0 + team.1.len()).contains(&i) || (sx % 2 == 0 && sy % 2 == 0) {
                    fb.set(sx, sy, t[i]);
                }
            }
        }
    }

    fn blit_where(
        &self, fb: &mut Framebuffer, f: &Frame, left: i32, top: i32, table: usize,
        keep: impl Fn(usize, usize) -> bool,
    ) {
        if left >= VIEW_W || top >= VIEW_H || left + f.w as i32 <= 0 || top + f.h as i32 <= 0 {
            return;
        }
        let t = &self.tables[table];
        for r in 0..f.h {
            let sy = top + r as i32;
            if !(0..VIEW_H).contains(&sy) {
                continue;
            }
            let row = sy as usize * FB_W;
            for c in 0..f.w {
                let sx = left + c as i32;
                if !(0..VIEW_W).contains(&sx) {
                    continue;
                }
                let i = self.set.pixel(f, c, r);
                if i != 0 && keep(c, r) {
                    fb.px[row + sx as usize] = t[i as usize];
                }
            }
        }
    }
}

/// How a picture shows through a veil (`MatchArt::blit_veiled`).
#[derive(Clone, Copy, Default)]
struct Veil {
    /// How much of it the veil covers, from its top.
    over: f32,
    /// Whether anything of it is left to see under the veil.
    left: bool,
    /// The sheen's clock.
    beat: u64,
}

/// How many ticks from one sheen across an invisible unit to the next.
const SHEEN_EVERY: u64 = 48;

impl Look {
    fn new(kind: usize, owner: u8, pos: (f32, f32), swung: Option<u64>) -> Look {
        Look { kind, owner, pos, facing: 0, want: 0, phase: 0.0, still: STAND_AFTER, vel: (0.0, 0.0), act: None, work: None, beat: 0, swung, cast: None, builder: false, morph: None, hid: false, turned: None }
    }
}

/// A player's side: 0 for player 1, 1 for the other.
fn side(owner: u8) -> usize {
    usize::from(owner != 1)
}

/// A kind's picture at rest, facing one way: its flier's first wing beat, or its standing.
fn rest<'a>(set: &'a SpriteSet, kinds: &[KindArt], kind: usize, facing: usize) -> &'a Frame {
    let ka = &kinds[kind];
    let s = &set.units[ka.sprite];
    if ka.air && !s.fly[facing].is_empty() { &s.fly[facing][0] } else { &s.stand[facing] }
}

/// How a unit of one kind turning into another is drawn, facing one way, on a side: between
/// its own ground and flying forms, use the landing. For two ground forms, look for a clip
/// in either direction. Otherwise whirl the pixels of their resting poses.
fn change(set: &SpriteSet, kinds: &[KindArt], tables: &[[Index; 256]], from: usize, into: usize, facing: usize, side: usize) -> Change {
    let (a, b) = (&kinds[from], &kinds[into]);
    if a.sprite == b.sprite && a.air != b.air && !set.units[a.sprite].land[facing].is_empty() {
        return Change::Flight { up: b.air };
    }
    if !a.air && !b.air {
        for (sprite, target, reverse) in [(a.sprite, b.sprite, false), (b.sprite, a.sprite, true)] {
            if set.units[sprite].transform_to.as_ref() == Some(&set.units[target].name) {
                return Change::Ground { sprite, reverse };
            }
        }
    }
    let pixels = |kind: usize| {
        let (f, t) = (rest(set, kinds, kind, facing), &tables[kinds[kind].table[side]]);
        (0..f.h)
            .flat_map(|y| (0..f.w).map(move |x| (x, y)))
            .filter_map(|(x, y)| match set.pixel(f, x, y) {
                0 => None,
                i => Some(Pixel { x: x as i32, y: y as i32, i: t[i as usize] }),
            })
            .collect::<Vec<_>>()
    };
    Change::Whirl(transform::pair(&pixels(from), &pixels(into)))
}

/// The impact frame `t` ticks in: a straight shot's plays at its own rate, a lobbed one's at
/// the art's (as in the sprite demo).
fn hit_frame(s: &UnitSprites, t: u64) -> usize {
    match s.straight {
        Some((_, ticks, _)) => (t / ticks.max(1) as u64) as usize,
        None => act_frame(t),
    }
}

/// The projectiles, from their manifests, each with the sprite of the unit form that throws
/// it (the forms' manifests say which).
fn projectiles(set: &SpriteSet) -> Vec<Projectile> {
    let forms = autorts_sim::art::read().unwrap_or_default();
    PROJECTILES
        .iter()
        .filter_map(|(name, text)| {
            let m: toml::Value = text.parse().ok()?;
            let int = |k: &str| m.get(k).and_then(|v| v.as_integer()).unwrap_or(0);
            let ranged = forms.iter().filter_map(|f| Some((f, f.ranged.as_ref()?))).find(|(_, s)| s.projectile.as_ref().is_some_and(|(p, _)| p == name));
            let (thrower, swing) = ranged?;
            let sprite = set.units.iter().position(|s| s.name == thrower.name.trim_end_matches("_air"))?;
            let apex = int("apex") as f32;
            let ticks_per_turn = m.get("shot").and_then(|s| s.get("ticks_per_frame")).and_then(|v| v.as_integer()).unwrap_or(1) as u64;
            let beam = (m.get("flight").and_then(|v| v.as_str()) == Some("beam")).then(|| (int("hold") as u64, int("fade") as u64, int("strike_height") as f32));
            let spread = match swing.volley {
                autorts_sim::art::Volley::Burst { spread, .. } => spread as f32,
                _ => 0.0,
            };
            Some(Projectile { name: name.to_string(), sprite, apex, ticks_per_turn, beam, spread })
        })
        .collect()
}

/// Where in a burst's spread a projectile strikes, from the spot: anywhere on a disc `spread`
/// px round it, evenly, as `pellet_ostrich.py`'s previews scatter its pellets; the same each
/// time it's drawn (*Claude's choice*: from who threw it, when, and which it is).
fn scatter(unit: u32, launched: u64, shot: u32, spread: f32) -> (f32, f32) {
    if spread <= 0.0 {
        return (0.0, 0.0);
    }
    // splitmix64.
    let mut h = ((unit as u64) << 40 ^ launched << 8 ^ shot as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    let (u, v) = ((h & 0xFFFF_FFFF) as f32 / 4_294_967_296.0, (h >> 32) as f32 / 4_294_967_296.0);
    let (r, a) = (spread * u.sqrt(), v * std::f32::consts::TAU);
    (r * a.cos(), r * a.sin())
}

/// Bresenham's line from one pixel to another, both ends in (as `beam_raptor.py` lays its beam).
fn line((mut x0, mut y0): (i32, i32), (x1, y1): (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x1 > x0 { 1 } else { -1 }, if y1 > y0 { 1 } else { -1 });
    let (mut err, mut out) = (dx + dy, Vec::new());
    loop {
        out.push((x0, y0));
        if (x0, y0) == (x1, y1) {
            return out;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

/// A colouring: each atlas index to the palette entry it's drawn in, for a side and a unit's
/// skins (None for as drawn). The team band goes to the side's band, exactly; the skins' shades
/// to their nearest entries; the rest stay as they are.
fn colouring(set: &SpriteSet, c: &Colours, side: usize, main: Option<[u8; 3]>, second: Option<[u8; 3]>) -> [Index; 256] {
    let mut t: [Index; 256] = std::array::from_fn(|i| i as Index);
    for r in &set.regions {
        let top = r.shades.iter().copied().fold(1.0, f32::max);
        for (k, &shade) in r.shades.iter().enumerate() {
            let i = r.first as usize + k;
            t[i] = match (r.part, if r.part == Part::Main { main } else { second }) {
                (Part::Team, _) => (c.band + side * c.team.1.len() + k) as Index,
                (_, Some(skin)) => c.nearest(colors::shade(skin, shade, top)),
                (_, None) => c.nearest(c.atlas[i]),
            };
        }
    }
    if let (Some([first, _]), Some(starts)) = (set.glow, c.glow) {
        for k in 0..colors::GLOW_LEN {
            t[first as usize + k] = (starts[side] + k) as Index;
        }
    }
    t
}

/// The match's colours for a screen that shows units outside a match (the cards): the art's
/// kept colours, the team colour on both sides' bands, and the skins' entries. `team` is one
/// of `colors::TEAM`.
pub(crate) fn screen_palette(pal: &mut Palette, team: [u8; 3]) {
    let c = colours();
    for i in FIRST_INDEX..256 {
        pal.set(i as Index, c.atlas[i]);
    }
    for side in 0..2 {
        c.paint_team(pal, side, team);
    }
    for (j, s) in c.skins.iter().enumerate() {
        pal.set((c.first_skin + j) as Index, *s);
    }
}

/// A unit's colouring in two skins (None for as drawn), on `screen_palette`: each of the
/// sprites' indexes to the palette entry it's drawn in.
pub(crate) fn skin_table(main: Option<[u8; 3]>, second: Option<[u8; 3]>) -> [Index; 256] {
    colouring(SpriteSet::shared(), colours(), 0, main, second)
}

/// The palette entry the units' colours draw a colour with.
pub(crate) fn nearest_entry(c: [u8; 3]) -> Index {
    colours().nearest(c)
}

/// A filled ellipse in the shadow colour, clipped to the map view. Over the map's art
/// (`on_art`), the ground under it in shade, as the units' shadows are.
fn shadow(fb: &mut Framebuffer, cx: i32, cy: i32, rx: i32, ry: i32, on_art: bool) {
    for dy in -ry..=ry {
        let y = cy + dy;
        if !(0..VIEW_H).contains(&y) {
            continue;
        }
        let half = (rx as f32 * (1.0 - (dy as f32 / (ry as f32 + 0.5)).powi(2)).max(0.0).sqrt()).round() as i32;
        let (x0, x1) = ((cx - half).max(0), (cx + half).min(VIEW_W - 1));
        if x0 <= x1 && on_art {
            shadows::shade(&mut fb.px[y as usize * FB_W + x0 as usize..=y as usize * FB_W + x1 as usize]);
        } else if x0 <= x1 {
            fb.fill_rect(x0, y, x1 - x0 + 1, 1, palette::SHADOW);
        }
    }
}

/// An ellipse's outline in the selection colour, clipped to the map view.
fn ellipse(fb: &mut Framebuffer, cx: i32, cy: i32, rx: i32, ry: i32) {
    let steps = 8 * rx.max(ry).max(1);
    for k in 0..steps {
        let t = k as f32 / steps as f32 * std::f32::consts::TAU;
        let (x, y) = (cx + (rx as f32 * t.cos()).round() as i32, cy + (ry as f32 * t.sin()).round() as i32);
        if (0..VIEW_H).contains(&y) && (0..VIEW_W).contains(&x) {
            fb.set(x, y, palette::SELECT);
        }
    }
}

#[cfg(test)]
#[path = "unit_art_tests.rs"]
mod tests;
