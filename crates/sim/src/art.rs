//! What the art says about when attacks land.
//!
//! Henry, 2026-12-10: "I think the projectiles should deal damage when they hit", and
//! "I think it should be bound to the art since some projectiles need to fly faster
//! (laser beams). Ultimately I think we should tie melee attack timing to the art as
//! well and just let that be a quirk of the game: the sprite you pick does matter very
//! slightly for timing purposes." So a melee hit lands at its animation's strike frame,
//! a shot leaves at its launch frame and does its damage when its projectile arrives,
//! flying as the projectile's art says. It isn't priced in points.
//!
//! Henry, 2026-12-13, shown that a sprite drawn to let fly sooner facing one way than
//! another sent an even fight to one side of the field: "It's okay to lose a little
//! faithfulness to the animation, the shot timing shouldn't depend on facing." So an attack
//! is timed the same whichever way its unit faces: by its sprite's east facing, the side-on
//! one (*Claude's choice*, `TIMED`), melee too. The picture keeps up: the game's client
//! shows each facing's own strike or launch frame on the tick the game lands it.
//!
//! The timing comes from the skin sets' manifests (`art/beetles/*.toml` and
//! `art/dinosaurs/*.toml`, laid out in `design/sprite-format.md`). Tower timing is
//! shared with the building sheets through `tower_swing` below.
//!
//! **Beams, bursts and pairs** (the dinosaurs': the raptor's eye beam, the ostrich's wing
//! bursts, the pterosaur's paired eye bolts). *Claude's choices* (2026-12-12):
//! - a beam does its damage as it leaves, as fast as anything can fly (Henry's "laser
//!   beams"); the sim keeps it a while after (`combat::Beam`) only so it can be drawn;
//! - attacks with several projectiles split the damage evenly across them, each
//!   doing its share when it arrives, so the attack does in all what its numbers say. A
//!   burst throws `rate` a tick from the start of its launch frame to the end of frame
//!   `until`, as the animation plays (fewer when it plays faster to fit); pairs throw two at
//!   once at each launch frame. A sequence (the sauropod) throws one per listed frame.
//!   Its effects (poison, slow, weaken) come with the first
//!   projectile only, so a burst doesn't stack them for every pellet; and a projectile called
//!   off because its target is gone calls off the rest of its attack too.
//!
//! **A unit's sprite sets its size too.** Henry, 2026-12-11: "move to radius-per-unit",
//! decided by "The sprite", "about 2/3rds of the drawn body ... (The circle covers the bulk
//! of the end, a few limbs poke out.)" So each unit names its sprite (`Unit::sprite`), and
//! its circle is its form's `radius`: a third of its standing (or flying) pictures'
//! average width, written into each manifest by the art's `sheets.py`. A flier is drawn as
//! the form's flying twin, a walker as its ground twin.
//!
//! *Claude's choices:* a special attack, whose animation has no strike or launch frame
//! and throws nothing, lands halfway through it; and an animation longer than the
//! unit's time between attacks plays faster to fit, so its strike comes sooner.

use std::sync::OnceLock;

use toml::Value;

use crate::data::AttackType;
use crate::jump::{Leap, Leaps};
use crate::world::TICKS_PER_SECOND;

/// Every manifest: the unit forms, in the order the army builder offers them, then the
/// projectiles.
const MANIFESTS: [(&str, &str); 48] = [
    ("beetle1", include_str!("../../../art/beetles/beetle1.toml")),
    ("beetle1_air", include_str!("../../../art/beetles/beetle1_air.toml")),
    ("beetle2", include_str!("../../../art/beetles/beetle2.toml")),
    ("beetle2_air", include_str!("../../../art/beetles/beetle2_air.toml")),
    ("megabeast", include_str!("../../../art/beetles/megabeast.toml")),
    ("ostrich", include_str!("../../../art/dinosaurs/ostrich.toml")),
    ("raptor", include_str!("../../../art/dinosaurs/raptor.toml")),
    ("pterosaur_air", include_str!("../../../art/dinosaurs/pterosaur_air.toml")),
    ("triceratops", include_str!("../../../art/dinosaurs/triceratops.toml")),
    ("sauropod", include_str!("../../../art/dinosaurs/sauropod.toml")),
    ("toad", include_str!("../../../art/amphibians/toad.toml")),
    ("axolotl", include_str!("../../../art/amphibians/axolotl.toml")),
    ("bullfrog", include_str!("../../../art/amphibians/bullfrog.toml")),
    ("treefrog_air", include_str!("../../../art/amphibians/treefrog_air.toml")),
    ("salamander", include_str!("../../../art/amphibians/salamander.toml")),
    ("robot2", include_str!("../../../art/robots/robot2.toml")),
    ("robot2_air", include_str!("../../../art/robots/robot2_air.toml")),
    ("robot2_buggy", include_str!("../../../art/robots/robot2_buggy.toml")),
    ("robot1", include_str!("../../../art/robots/robot1.toml")),
    ("robot3", include_str!("../../../art/robots/robot3.toml")),
    ("caecilian", include_str!("../../../art/amphibians/caecilian.toml")),
    ("kentrosaurus", include_str!("../../../art/dinosaurs/kentrosaurus.toml")),
    ("giraffe_beetle", include_str!("../../../art/beetles/giraffe_beetle.toml")),
    ("cube_worker", include_str!("../../../art/aliens/cube_worker.toml")),
    ("cube_bolt", include_str!("../../../art/aliens/cube_bolt.toml")),
    ("oct_skirmisher", include_str!("../../../art/aliens/oct_skirmisher.toml")),
    ("oct_needle", include_str!("../../../art/aliens/oct_needle.toml")),
    ("ico_mage", include_str!("../../../art/aliens/ico_mage.toml")),
    ("ico_pulse", include_str!("../../../art/aliens/ico_pulse.toml")),
    ("dod_guard", include_str!("../../../art/aliens/dod_guard.toml")),
    ("dod_shell", include_str!("../../../art/aliens/dod_shell.toml")),
    ("tetra_rider_air", include_str!("../../../art/aliens/tetra_rider_air.toml")),
    ("tetra_dart", include_str!("../../../art/aliens/tetra_dart.toml")),
    ("crossbow_bolt", include_str!("../../../art/beetles/crossbow_bolt.toml")),
    ("quill", include_str!("../../../art/dinosaurs/quill.toml")),
    ("crystal", include_str!("../../../art/beetles/crystal.toml")),
    ("spire_missile", include_str!("../../../art/beetles/spire_missile.toml")),
    ("horn", include_str!("../../../art/beetles/horn.toml")),
    ("stone", include_str!("../../../art/beetles/stone.toml")),
    ("beam", include_str!("../../../art/dinosaurs/beam.toml")),
    ("pellet", include_str!("../../../art/dinosaurs/pellet.toml")),
    ("bolt", include_str!("../../../art/dinosaurs/bolt.toml")),
    ("spit", include_str!("../../../art/amphibians/spit.toml")),
    ("orb", include_str!("../../../art/amphibians/orb.toml")),
    ("croak", include_str!("../../../art/amphibians/croak.toml")),
    ("chime", include_str!("../../../art/amphibians/chime.toml")),
    ("flame", include_str!("../../../art/amphibians/flame.toml")),
    ("pulse", include_str!("../../../art/robots/pulse.toml")),
];

/// How each ground form jumps a cliff, worked out from its frames by the client, which has
/// them (`jumps::table`): what the manifests say of a jump is how it's drawn.
const JUMPS: &str = include_str!("../../../art/jumps.toml");

/// What a building's picture was drawn for (art/buildings.md), and so what a deck's building
/// is, which is what gives it its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingRole {
    Hall,
    Supply,
    /// Stands on an energy node.
    Energy,
    /// Trains nothing.
    Research,
    /// Trains units, none of them big walkers and not all of them fliers.
    Training,
    /// All it trains flies.
    Flying,
    /// Trains a big walker.
    Heavy,
}

impl BuildingRole {
    /// How many tiles it takes, across and down.
    pub const fn size(self) -> [u32; 2] {
        match self {
            BuildingRole::Hall | BuildingRole::Heavy => [4, 3],
            BuildingRole::Research => [3, 3],
            BuildingRole::Training => [3, 2],
            BuildingRole::Supply | BuildingRole::Energy | BuildingRole::Flying => [2, 2],
        }
    }
}

/// A building's picture, by its name in the client's `unit_art/buildings.rs`.
#[derive(Debug, PartialEq, Eq)]
pub struct BuildingPicture {
    pub name: &'static str,
    /// Whose it is: a form's `set`.
    pub set: &'static str,
    pub role: BuildingRole,
}

const fn drawn(name: &'static str, set: &'static str, role: BuildingRole) -> BuildingPicture {
    BuildingPicture { name, set, role }
}

/// Every building's picture but the towers', a set at a time. The robots and the Holoplayers
/// have three each.
#[rustfmt::skip]
pub static BUILDING_PICTURES: [BuildingPicture; 27] = {
    use BuildingRole::*;
    [
        drawn("great_nest",      "beetles", Hall),
        drawn("beast_den",       "beetles", Heavy),
        drawn("observatory",     "beetles", Research),
        drawn("warren",          "beetles", Training),
        drawn("roost",           "beetles", Flying),
        drawn("supply_pod",      "beetles", Supply),
        drawn("extractor",       "beetles", Energy),
        drawn("lotus_hall",      "amphibians", Hall),
        drawn("drum_lodge",      "amphibians", Heavy),
        drawn("marsh_alchemist", "amphibians", Research),
        drawn("reedguard",       "amphibians", Training),
        drawn("nursery",         "amphibians", Flying),
        drawn("lily_pond",       "amphibians", Supply),
        drawn("springwheel",     "amphibians", Energy),
        drawn("sun_gate",        "dinosaurs", Hall),
        drawn("titan_works",     "dinosaurs", Heavy),
        drawn("fossil_archive",  "dinosaurs", Research),
        drawn("horn_guard",      "dinosaurs", Training),
        drawn("ember_eye",       "dinosaurs", Flying),
        drawn("clutch_vault",    "dinosaurs", Supply),
        drawn("deepwell",        "dinosaurs", Energy),
        drawn("works",           "robots", Heavy),
        drawn("relay",           "robots", Research),
        drawn("turbine",         "robots", Supply),
        drawn("player_hub",      "aliens", Hall),
        drawn("phase_gate",      "aliens", Research),
        drawn("cube_cache",      "aliens", Supply),
    ]
};

/// The facings a manifest draws, in its order; the west side is the east side flipped.
const DRAWN: [&str; 5] = ["S", "SE", "E", "NE", "N"];

/// The drawn facing every attack is timed by, whichever way its unit faces: east, the
/// side-on one, as a walk's pace is the side-on stride's (*Claude's choice*, 2026-12-13).
pub const TIMED: usize = 2;

/// How a projectile flies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flight {
    /// Arcing, in the air this many ticks whatever the distance (the Megabeast's crystal).
    Lobbed { ticks: u32 },
    /// Straight at the target, this many pixels a tick (the 2x2's horn, the 1x1's stone, the
    /// ostrich's pellets, the pterosaur's bolts).
    Straight { px_per_tick: u32 },
    /// A beam (the raptor's eye beam): it reaches its target as it leaves. It shows for
    /// `hold` ticks, then fades for `fade`.
    Beam { hold: u32, fade: u32 },
}

/// How many projectiles an attack throws, and when.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Volley {
    /// One, at its launch frame (or none, for a hit).
    #[default]
    One,
    /// A burst (the ostrich's pellets): from the start of the launch frame to the end of
    /// frame `until`, `rate_milli` thousandths of a projectile a tick (1500: one, then two,
    /// by turns), each striking up to `spread` px from the spot as drawn.
    Burst { until: u32, rate_milli: u32, spread: u32 },
    /// One at each listed frame, as the sauropod's two sides flash in turn.
    Sequence { frames: Vec<u32> },
    /// Pairs (the pterosaur's eyes): two at once at each of these frames.
    Pairs { frames: Vec<u32> },
}

/// One attack animation: how long it is, and the frame its hit lands or its (first) shot
/// leaves at as drawn, by drawn facing. The game times it by one facing's frame (`TIMED`)
/// whichever way the unit faces; the others are for the picture, which shows its own
/// facing's frame as the attack lands.
#[derive(Clone, Debug, PartialEq)]
pub struct Swing {
    pub frames: u32,
    pub fps: u32,
    pub at: [u32; 5],
    /// The projectile it throws, by name, and how it flies.
    pub projectile: Option<(String, Flight)>,
    /// How many it throws, and when.
    pub volley: Volley,
}

/// Both tower sheets release on the same frame in all eight directions. Spit
/// flies at the speed of a beetle stone, needles at the speed of a straight bolt.
pub const TOWER_FRAMES: u32 = 48;
pub const TOWER_FPS: u32 = 20;
pub const TOWER_LAUNCH: u32 = 21;

pub fn tower_swing(air_only: bool) -> Swing {
    let (name, px_per_tick) = if air_only { ("needle", 32) } else { ("spitter", 20) };
    Swing {
        frames: TOWER_FRAMES,
        fps: TOWER_FPS,
        at: [TOWER_LAUNCH; 5],
        projectile: Some((name.into(), Flight::Straight { px_per_tick })),
        volley: Volley::One,
    }
}

/// A unit form: its name, whether it flies, its twin in the other medium, its circle,
/// and its attack animations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    pub name: String,
    /// The skin set it's drawn in (its manifest's `set`: the folder it's in).
    pub set: String,
    pub air: bool,
    /// Its flying form, for a ground form, or its ground form, for a flying one.
    pub twin: Option<String>,
    /// Its circle's radius, in pixels.
    pub radius: u32,
    pub melee: Option<Swing>,
    pub ranged: Option<Swing>,
    pub special: Option<Swing>,
    /// Optional replacement for a stationary ground form's non-melee attacks.
    pub siege_fire: Option<Swing>,
    /// How it jumps a cliff, for a ground form (`JUMPS`).
    pub leaps: Leaps,
}

impl Form {
    /// Only the stationary unit definition deploys. A stopped walker still uses its mobile attacks.
    pub fn attack(&self, kind: AttackType, stationary: bool) -> Option<&Swing> {
        if stationary && !self.air && kind != AttackType::Melee && self.siege_fire.is_some() {
            return self.siege_fire.as_ref();
        }
        self.swing(kind)
    }

    pub fn swing(&self, kind: AttackType) -> Option<&Swing> {
        match kind {
            AttackType::Melee => self.melee.as_ref(),
            AttackType::Ranged => self.ranged.as_ref(),
            AttackType::Special => self.special.as_ref(),
        }
    }
}

/// The form a unit with this sprite is drawn as: the named form, or its twin if the
/// named one is for the other medium. None if neither flies (or walks) as the unit does.
pub fn find(sprite: &str, flies: bool) -> Option<&'static Form> {
    let named = forms().iter().find(|f| f.name == sprite)?;
    if named.air == flies {
        return Some(named);
    }
    let twin = named.twin.as_deref()?;
    forms().iter().find(|f| f.name == twin && f.air == flies)
}

/// The form a unit with this sprite is drawn as, or failing that the 1x1 beetle's (the
/// data check reports a sprite that doesn't fit).
pub fn form(sprite: &str, flies: bool) -> &'static Form {
    find(sprite, flies).unwrap_or_else(|| find(DEFAULT, flies).expect("the 1x1 beetle walks and flies"))
}

/// The radius, in pixels, from which a unit counts as big (Lockdown's "big" condition):
/// three quarters of a tile, so the Megabeast and the 2x2's flying form (31) are, and the
/// 2x2 (19) isn't. *Claude's choice* (2026-12-11), for what size 3 and up was.
pub const BIG_RADIUS: i32 = 24;

/// The sprite a new unit gets.
pub const DEFAULT: &str = "beetle1";

/// Every form a unit can be drawn as.
pub fn forms() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| read().expect("the skin sets' manifests read"))
}

fn manifest(name: &str) -> Result<Value, String> {
    let text = MANIFESTS.iter().find(|(n, _)| *n == name).ok_or(format!("no manifest {name}"))?.1;
    text.parse::<Value>().map_err(|e| format!("{name}: {e}"))
}

fn num(v: &Value, key: &str) -> Option<u32> {
    v.get(key).and_then(Value::as_integer).map(|n| n as u32)
}

/// The forms' attack animations, from their manifests.
pub fn read() -> Result<Vec<Form>, String> {
    let mut out = Vec::new();
    let jumps = JUMPS.parse::<Value>().map_err(|e| format!("jumps: {e}"))?;
    for (name, text) in MANIFESTS {
        // The projectiles are read with the forms that throw them.
        if text.parse::<Value>().map_err(|e| format!("{name}: {e}"))?.get("kind").and_then(Value::as_str) == Some("projectile") {
            continue;
        }
        let m = manifest(name)?;
        let air = match m.get("form").and_then(Value::as_str) {
            Some("ground") => false,
            Some("air") => true,
            other => return Err(format!("{name}: form {other:?}")),
        };
        let twin = m.get(if air { "ground_form" } else { "air_form" }).and_then(Value::as_str).map(str::to_string);
        let radius = num(&m, "radius").filter(|&r| r > 0).ok_or(format!("{name}: radius"))?;
        let set = m.get("set").and_then(Value::as_str).ok_or(format!("{name}: set"))?.to_string();
        let mut form = Form { name: name.to_string(), set, air, twin, radius, ..Form::default() };
        if !air {
            let its = jumps.get(name).ok_or(format!("{name} has no jumps: write them with cargo run -p autorts-client --example jump_table"))?;
            for (leap, way) in form.leaps.leaps.iter_mut().zip(Leaps::NAMES) {
                let n: Vec<i64> = its.get(way).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_integer).collect()).unwrap_or_default();
                let [take, land, crouch, air, settle] = n[..] else { return Err(format!("{name}: {way} jumps {n:?}")) };
                *leap = Leap { take: take as i32, land: land as i32, crouch: crouch as u32, air: (air as u32).max(1), settle: settle as u32 };
            }
        }
        for (anim, slot) in [
            ("melee", &mut form.melee), ("ranged", &mut form.ranged), ("special", &mut form.special),
            ("siege_fire", &mut form.siege_fire),
        ] {
            let source = if anim == "siege_fire" { m.get("siege") } else { Some(&m) };
            let Some(a) = source.and_then(|table| table.get(anim)) else { continue };
            let frames = num(a, "frames").ok_or(format!("{name} {anim}: frames"))?;
            let fps = num(a, "fps").ok_or(format!("{name} {anim}: fps"))?;
            // The strike frame, the launch frame (one, one per facing, or a list), or
            // halfway.
            let key = if anim == "melee" { "strike" } else { "launch" };
            let mut volley = Volley::One;
            let at = match a.get(key) {
                Some(Value::Integer(n)) => [*n as u32; 5],
                Some(Value::Table(t)) => {
                    let mut at = [0; 5];
                    for (i, f) in DRAWN.iter().enumerate() {
                        at[i] = t.get(*f).and_then(Value::as_integer).ok_or(format!("{name} {anim}: {key} {f}"))? as u32;
                    }
                    at
                }
                Some(Value::Array(list)) if key == "launch" => {
                    let frames: Vec<u32> = list.iter().map(|v| v.as_integer().map(|n| n as u32)).collect::<Option<_>>().ok_or(format!("{name} {anim}: {key}"))?;
                    let first = *frames.first().ok_or(format!("{name} {anim}: no {key} frames"))?;
                    volley = if a.get("from_other").is_some() { Volley::Pairs { frames } } else { Volley::Sequence { frames } };
                    [first; 5]
                }
                _ if anim == "special" => [frames / 2; 5],
                _ => return Err(format!("{name} {anim}: {key}")),
            };
            if let Some(until) = num(a, "until") {
                let rate = a.get("rate").and_then(|v| v.as_float().or(v.as_integer().map(|n| n as f64))).filter(|&r| r > 0.0).ok_or(format!("{name} {anim}: rate"))?;
                let spread = a.get("spread").and_then(|v| v.as_float().or(v.as_integer().map(|n| n as f64))).unwrap_or(0.0);
                volley = Volley::Burst { until, rate_milli: (rate * 1000.0).round() as u32, spread: spread.round() as u32 };
            }
            let projectile = match a.get("projectile").and_then(Value::as_str) {
                Some(p) => {
                    let pm = manifest(p)?;
                    let flight = match pm.get("flight").and_then(Value::as_str) {
                        Some("lobbed") => Flight::Lobbed { ticks: num(&pm, "ticks").ok_or(format!("{p}: ticks"))? },
                        Some("straight") => Flight::Straight { px_per_tick: num(&pm, "speed").ok_or(format!("{p}: speed"))? },
                        Some("beam") => Flight::Beam { hold: num(&pm, "hold").ok_or(format!("{p}: hold"))?, fade: num(&pm, "fade").unwrap_or(0) },
                        other => return Err(format!("{p}: flight {other:?}")),
                    };
                    Some((p.to_string(), flight))
                }
                None => None,
            };
            *slot = Some(Swing { frames, fps, at, projectile, volley });
        }
        out.push(form);
    }
    Ok(out)
}

/// The drawn facing (S, SE, E, NE, N) a unit faces toward (dx, dy), screen axes (y down),
/// the west side as its east twin. Whole-number arithmetic, so it repeats exactly.
pub fn facing(dx: i64, dy: i64) -> usize {
    let (ax, ay) = (dx.abs(), dy.abs());
    // Within 22.5 degrees of an axis (tan 22.5 is about 0.4142).
    if ax * 10_000 <= ay * 4_142 {
        if dy >= 0 { 0 } else { 4 }
    } else if ay * 10_000 <= ax * 4_142 {
        2
    } else if dy > 0 {
        1
    } else {
        3
    }
}

impl Swing {
    /// Ticks from the start of the animation to its strike or launch, whichever way the unit
    /// faces (as its `TIMED` facing is drawn), for a unit that attacks every `cooldown`
    /// ticks: an animation longer than that plays faster to fit.
    pub fn ticks_to(&self, cooldown: u32) -> u32 {
        self.tick_of(self.at[TIMED], cooldown)
    }

    /// Ticks from the start of the animation to the start of a frame, played as `ticks_to`
    /// plays it.
    fn tick_of(&self, frame: u32, cooldown: u32) -> u32 {
        let tps = TICKS_PER_SECOND;
        let at = (frame * tps * 2 + self.fps) / (2 * self.fps);
        let whole = (self.frames * tps).div_ceil(self.fps);
        if cooldown > 0 && cooldown < whole { at * cooldown / whole } else { at }
    }

    /// Ticks from the start of the animation to each of its hits or shots, in order: one at
    /// its strike or launch frame; a burst's, `rate` a tick from the start of its launch frame
    /// to the end of frame `until`, or one or two at each listed frame.
    pub fn releases(&self, cooldown: u32) -> Vec<u32> {
        match &self.volley {
            Volley::One => vec![self.ticks_to(cooldown)],
            Volley::Sequence { frames } => frames.iter().map(|&f| self.tick_of(f, cooldown)).collect(),
            Volley::Pairs { frames } => frames.iter().flat_map(|&f| [self.tick_of(f, cooldown); 2]).collect(),
            Volley::Burst { until, rate_milli, .. } => {
                let start = self.ticks_to(cooldown);
                let end = self.tick_of(until + 1, cooldown).max(start + 1);
                let mut out = Vec::new();
                for (i, t) in (start..end).enumerate() {
                    // By the end of each tick, as many as the rate makes it, whole.
                    let (before, by) = (i as u64 * *rate_milli as u64 / 1000, (i as u64 + 1) * *rate_milli as u64 / 1000);
                    out.extend(std::iter::repeat_n(t, (by - before) as usize));
                }
                if out.is_empty() {
                    out.push(start);
                }
                out
            }
        }
    }
}

impl Flight {
    /// Ticks in the air over a distance in pixels: none for a beam.
    pub fn ticks(&self, px: i64) -> u32 {
        match *self {
            Flight::Lobbed { ticks } => ticks,
            Flight::Straight { px_per_tick } => (px.max(0) as u64).div_ceil(px_per_tick.max(1) as u64).max(1) as u32,
            Flight::Beam { .. } => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kentrosaurus_strikes_on_the_spin_and_fires_two_quills() {
        let k = form("kentrosaurus", false);
        assert_eq!(k.radius, 24);
        assert_eq!(k.melee.as_ref().unwrap().ticks_to(100), 11);
        let shot = k.ranged.as_ref().unwrap();
        assert_eq!(shot.projectile, Some(("quill".into(), Flight::Straight { px_per_tick: 20 })));
        assert_eq!(shot.releases(100), [10, 12]);
        assert_eq!(shot.releases(10), [5, 6]);
    }

    #[test]
    fn tetrahedron_rider_is_air_only_and_launches_one_dart() {
        assert!(find("tetra_rider_air", false).is_none());
        let rider = form("tetra_rider_air", true);
        assert_eq!((rider.set.as_str(), rider.radius), ("aliens", 11));
        assert_eq!(rider.melee.as_ref().unwrap().ticks_to(100), 10);
        let shot = rider.ranged.as_ref().unwrap();
        assert_eq!(shot.projectile, Some(("tetra_dart".into(), Flight::Straight { px_per_tick: 15 })));
        assert_eq!(shot.releases(100), [10]);
    }

    #[test]
    fn guard_bashes_and_releases_one_shell_on_frame_four() {
        let guard = form("dod_guard", false);
        assert_eq!(guard.set, "aliens");
        assert_eq!(guard.radius, 15);
        assert_eq!(guard.melee.as_ref().unwrap().ticks_to(100), 10);
        let shot = guard.ranged.as_ref().unwrap();
        assert_eq!(shot.projectile, Some(("dod_shell".into(), Flight::Straight { px_per_tick: 13 })));
        assert_eq!(shot.releases(100), [10]);
    }

    #[test]
    fn mage_strikes_and_releases_one_pulse_on_frame_four() {
        let mage = form("ico_mage", false);
        assert_eq!(mage.set, "aliens");
        assert_eq!(mage.radius, 15);
        assert_eq!(mage.melee.as_ref().unwrap().ticks_to(100), 10);
        let shot = mage.ranged.as_ref().unwrap();
        assert_eq!(shot.projectile, Some(("ico_pulse".into(), Flight::Straight { px_per_tick: 14 })));
        assert_eq!(shot.releases(100), [10]);
    }

    #[test]
    fn skirmisher_strikes_on_frame_four_and_fires_one_needle() {
        let skirmisher = form("oct_skirmisher", false);
        assert_eq!(skirmisher.set, "aliens");
        assert_eq!(skirmisher.radius, 16);
        assert_eq!(skirmisher.melee.as_ref().unwrap().ticks_to(100), 10);
        let shot = skirmisher.ranged.as_ref().unwrap();
        assert_eq!(shot.projectile, Some(("oct_needle".into(), Flight::Straight { px_per_tick: 15 })));
        assert_eq!(shot.releases(100), [10]);
    }

    #[test]
    fn the_cube_worker_strikes_and_fires_on_frame_four() {
        let worker = form("cube_worker", false);
        assert_eq!(worker.set, "aliens");
        assert_eq!(worker.radius, 12);
        assert_eq!(worker.melee.as_ref().unwrap().ticks_to(100), 10);
        let shot = worker.ranged.as_ref().unwrap();
        assert_eq!(shot.projectile, Some(("cube_bolt".into(), Flight::Straight { px_per_tick: 13 })));
        assert_eq!(shot.releases(100), [10]);
    }

    #[test]
    fn giraffe_beetle_connects_on_the_second_slash_and_fires_a_single_bolt() {
        let beetle = form("giraffe_beetle", false);
        assert_eq!(beetle.radius, 42);
        assert_eq!(beetle.melee.as_ref().unwrap().ticks_to(100), 17);
        let attack = beetle.ranged.as_ref().unwrap();
        assert_eq!(attack.projectile, Some(("crossbow_bolt".into(), Flight::Straight { px_per_tick: 36 })));
        assert_eq!(attack.releases(100), [12]);
        assert_eq!(attack.releases(15), [6]);
    }

    #[test]
    fn the_beetles_say_when_their_attacks_land() {
        let forms = read().unwrap();
        let names: Vec<&str> = forms.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, [
            "beetle1", "beetle1_air", "beetle2", "beetle2_air", "megabeast", "ostrich", "raptor", "pterosaur_air",
            "triceratops", "sauropod", "toad", "axolotl", "bullfrog", "treefrog_air", "salamander",
            "robot2", "robot2_air", "robot2_buggy", "robot1", "robot3", "caecilian", "kentrosaurus", "giraffe_beetle",
            "cube_worker", "oct_skirmisher", "ico_mage", "dod_guard", "tetra_rider_air",
        ]);
        // The 1x1 strikes at frame 4 of 8 at 10 a second: 0.4 s, 10 ticks.
        let b1 = form("beetle1", false);
        assert_eq!(b1.melee.as_ref().unwrap().ticks_to(100), 10);
        // Its stone leaves at frame 5 and flies 20 px a tick.
        let r = b1.ranged.as_ref().unwrap();
        assert_eq!(r.ticks_to(100), 12);
        assert_eq!(r.projectile, Some(("stone".into(), Flight::Straight { px_per_tick: 20 })));
        assert_eq!(Flight::Straight { px_per_tick: 20 }.ticks(192), 10);
        // The Megabeast's crystal leaves at frame 2 and is in the air 18 ticks, whatever the
        // distance.
        let m = form("megabeast", false).ranged.as_ref().unwrap();
        assert_eq!(m.ticks_to(100), 5);
        assert_eq!(m.projectile.as_ref().unwrap().1.ticks(32), 18);
        let beast = form("megabeast", false);
        assert_eq!(beast.attack(AttackType::Ranged, false), Some(m));
        assert!(beast.swing(AttackType::Special).unwrap().projectile.is_none());
        assert_eq!(beast.attack(AttackType::Melee, true), beast.melee.as_ref());
        for kind in [AttackType::Ranged, AttackType::Special] {
            let fire = beast.attack(kind, true).unwrap();
            assert_eq!((fire.frames, fire.at, fire.fps), (11, [4; 5], 10));
            assert_eq!(fire.projectile, Some(("spire_missile".into(), Flight::Lobbed { ticks: 22 })));
        }
        // The 2x2's horn is drawn leaving at frame 0 facing north and 2 facing north-east.
        // The game lets it fly as its east facing has it, at frame 1, 2 ticks in, whichever
        // way it faces (Henry, 2026-12-13: "the shot timing shouldn't depend on facing").
        let h = form("beetle2", false).ranged.as_ref().unwrap();
        assert_eq!((h.at, h.ticks_to(100)), ([1, 1, 1, 2, 0], 2));
        // In the air it's drawn at frame 3 facing south and 1 most ways: timed at east's 2.
        let ha = form("beetle2", true).ranged.as_ref().unwrap();
        assert_eq!((ha.at, ha.ticks_to(100)), ([3, 1, 2, 1, 1], 5));
        // A special lands halfway.
        assert_eq!(b1.special.as_ref().unwrap().ticks_to(100), 10);
        // An attack every 8 ticks plays the 20-tick swing faster: 10 * 8 / 20.
        assert_eq!(b1.melee.as_ref().unwrap().ticks_to(8), 4);
        // Each throws one at a time.
        assert_eq!(r.releases(100), [12]);
        assert_eq!(h.releases(100), [2]);
    }

    #[test]
    fn the_robot_forms_hit_on_their_own_frames() {
        for (name, ticks) in [("robot2", 5), ("robot2_air", 7), ("robot2_buggy", 2), ("robot3", 10)] {
            let f = form(name, name.ends_with("_air"));
            assert_eq!(f.melee.as_ref().unwrap().ticks_to(100), ticks);
            let ranged = f.ranged.as_ref().unwrap();
            assert_eq!(ranged.releases(100), [7]);
            assert_eq!(ranged.projectile, Some(("pulse".into(), Flight::Straight { px_per_tick: 24 })));
        }
    }

    #[test]
    fn the_two_wheeler_fires_alternate_hands() {
        let bot = form("robot1", false);
        assert_eq!(bot.melee.as_ref().unwrap().ticks_to(100), 7);
        let ranged = bot.ranged.as_ref().unwrap();
        assert_eq!(ranged.releases(100), [5, 10]);
        assert_eq!(ranged.projectile, Some(("pulse".into(), Flight::Straight { px_per_tick: 24 })));
    }

    /// The dinosaurs' beam, burst and pairs.
    #[test]
    fn the_dinosaurs_beam_burst_and_pair() {
        // The raptor's eye beam is drawn leaving at frame 2 facing south and 1 the other ways:
        // it leaves at frame 1, 2 ticks in, whichever way the raptor faces. It reaches its
        // target as it leaves; it shows 7 ticks and fades for 2.
        let beam = form("raptor", false).ranged.as_ref().unwrap();
        assert_eq!(beam.projectile, Some(("beam".into(), Flight::Beam { hold: 7, fade: 2 })));
        assert_eq!((beam.at, beam.releases(100)), ([2, 1, 1, 1, 1], vec![2]));
        assert_eq!(Flight::Beam { hold: 7, fade: 2 }.ticks(300), 0);
        // Its katana is drawn landing at frame 4 facing east or south, 3 on the diagonals
        // and 1 facing north: it lands at frame 4, 10 ticks in, every way.
        let slash = form("raptor", false).melee.as_ref().unwrap();
        assert_eq!((slash.at, slash.ticks_to(100)), ([4, 3, 4, 3, 1], 10));
        // The ostrich's kick, drawn at frame 2 facing north, lands at its frame 3.
        let kick = form("ostrich", false).melee.as_ref().unwrap();
        assert_eq!((kick.at, kick.ticks_to(100)), ([3, 3, 3, 3, 2], 7));
        // The ostrich's pellets leave from the start of frame 1 (tick 2) to the end of frame
        // 5 (tick 14), one, then two, by turns: 18, at 32 px a tick.
        let burst = form("ostrich", false).ranged.as_ref().unwrap();
        assert_eq!(burst.volley, Volley::Burst { until: 5, rate_milli: 1500, spread: 7 });
        assert_eq!(burst.projectile, Some(("pellet".into(), Flight::Straight { px_per_tick: 32 })));
        let r = burst.releases(100);
        assert_eq!(r.len(), 18);
        assert_eq!(&r[..6], [2, 3, 3, 4, 5, 5]);
        assert_eq!(*r.last().unwrap(), 13);
        // Played twice as fast, it lasts half as long, at the same rate: 6 ticks, 9 pellets.
        let fast = burst.releases(10);
        assert_eq!((fast[0], fast.len(), *fast.last().unwrap()), (1, 9, 6));
        // The triceratops shares the bolt art, with a single release on frame 2.
        let trike = form("triceratops", false);
        assert_eq!(trike.melee.as_ref().unwrap().ticks_to(100), 10);
        let shot = trike.ranged.as_ref().unwrap();
        assert_eq!(shot.releases(100), [5]);
        assert_eq!(shot.projectile, Some(("bolt".into(), Flight::Straight { px_per_tick: 32 })));
        // One bolt at each flash, even at a shorter cooldown. The stomp lands on frame 6.
        let sauropod = form("sauropod", false);
        assert_eq!(sauropod.melee.as_ref().unwrap().ticks_to(100), 14);
        let shots = sauropod.ranged.as_ref().unwrap();
        assert_eq!(shots.projectile, shot.projectile);
        assert_eq!(shots.releases(100), [5, 10]);
        assert_eq!(shots.releases(8), [2, 4]);
        for (name, shot, speed) in [
            ("toad", "spit", 13), ("axolotl", "orb", 18), ("bullfrog", "croak", 17),
            ("treefrog_air", "chime", 19), ("salamander", "flame", 15), ("caecilian", "pulse", 24),
        ] {
            let unit = form(name, name.ends_with("_air"));
            assert_eq!(unit.melee.as_ref().unwrap().ticks_to(100), 10);
            let ranged = unit.ranged.as_ref().unwrap();
            assert_eq!(ranged.releases(100), [10]);
            assert_eq!(ranged.projectile, Some((shot.into(), Flight::Straight { px_per_tick: speed })));
        }
        // The pterosaur never lands: it's a flier alone. Its bolts leave both eyes at once at
        // frames 3 and 5.
        assert_eq!(find("pterosaur_air", false), None);
        let pairs = form("pterosaur_air", true).ranged.as_ref().unwrap();
        assert_eq!(pairs.volley, Volley::Pairs { frames: vec![3, 5] });
        assert_eq!(pairs.releases(100), [7, 7, 12, 12]);
        assert_eq!(pairs.projectile, Some(("bolt".into(), Flight::Straight { px_per_tick: 32 })));
    }

    /// A unit's sprite names its form, the flying twin for a flier and the ground twin for a
    /// walker; each has its circle (Henry, 2026-12-11: "about 2/3rds of the drawn body").
    #[test]
    fn a_sprite_gives_its_form_and_circle() {
        let radius = |s: &str, flies: bool| find(s, flies).map(|f| (f.name.as_str(), f.radius));
        assert_eq!(radius("beetle1", false), Some(("beetle1", 9)));
        assert_eq!(radius("beetle1", true), Some(("beetle1_air", 17)));
        assert_eq!(radius("beetle1_air", false), Some(("beetle1", 9)));
        assert_eq!(radius("beetle2", false), Some(("beetle2", 19)));
        assert_eq!(radius("beetle2_air", true), Some(("beetle2_air", 31)));
        assert_eq!(radius("megabeast", false), Some(("megabeast", 31)));
        assert_eq!(radius("ostrich", false), Some(("ostrich", 12)));
        assert_eq!(radius("raptor", false), Some(("raptor", 12)));
        assert_eq!(radius("pterosaur_air", true), Some(("pterosaur_air", 26)));
        assert_eq!(radius("treefrog_air", true), Some(("treefrog_air", 14)));
        assert_eq!(radius("treefrog_air", false), None);
        assert_eq!(radius("robot2_air", false), Some(("robot2", 19)));
        assert_eq!(radius("robot2", true), Some(("robot2_air", 25)));
        assert_eq!(radius("robot2_buggy", false), Some(("robot2_buggy", 26)));
        assert_eq!(radius("robot2_buggy", true), None);
        assert_eq!(radius("robot1", false), Some(("robot1", 12)));
        assert_eq!(radius("robot3", false), Some(("robot3", 31)));
        assert_eq!(radius("triceratops", false), Some(("triceratops", 29)));
        assert_eq!(radius("triceratops", true), None);
        assert_eq!(radius("sauropod", false), Some(("sauropod", 33)));
        assert_eq!(radius("sauropod", true), None);
        for (name, px) in [("toad", 8), ("axolotl", 8), ("bullfrog", 16), ("salamander", 19), ("caecilian", 19)] {
            assert_eq!(radius(name, false), Some((name, px)));
            assert_eq!(radius(name, true), None);
        }
        // A walker can't be the pterosaur, nor a flier the ostrich: drawn as the 1x1.
        assert_eq!(radius("pterosaur_air", false), None);
        assert_eq!(radius("ostrich", true), None);
        assert_eq!(form("pterosaur_air", false).name, "beetle1");
        // The Megabeast doesn't fly, and an unknown sprite is none: drawn as the 1x1.
        assert_eq!(radius("megabeast", true), None);
        assert_eq!(radius("nothing", false), None);
        assert_eq!(form("megabeast", true).name, "beetle1_air");
    }

    #[test]
    fn facings_split_the_compass_in_eight() {
        assert_eq!(facing(0, 10), 0); // south
        assert_eq!(facing(10, 10), 1); // south-east
        assert_eq!(facing(10, 0), 2); // east
        assert_eq!(facing(-10, 0), 2); // west, as east flipped
        assert_eq!(facing(-10, -10), 3); // north-west, as north-east
        assert_eq!(facing(0, -10), 4); // north
        assert_eq!(facing(0, 0), 0);
    }
}
