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
//! The timing comes from the skin set's manifests (`art/beetles/*.toml`, laid out in
//! `design/sprite-format.md`). Buildings have no art yet, so their attacks land at once,
//! as before.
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
use crate::world::TICKS_PER_SECOND;

const MANIFESTS: [(&str, &str); 8] = [
    ("beetle1", include_str!("../../../art/beetles/beetle1.toml")),
    ("beetle1_air", include_str!("../../../art/beetles/beetle1_air.toml")),
    ("beetle2", include_str!("../../../art/beetles/beetle2.toml")),
    ("beetle2_air", include_str!("../../../art/beetles/beetle2_air.toml")),
    ("megabeast", include_str!("../../../art/beetles/megabeast.toml")),
    ("crystal", include_str!("../../../art/beetles/crystal.toml")),
    ("horn", include_str!("../../../art/beetles/horn.toml")),
    ("stone", include_str!("../../../art/beetles/stone.toml")),
];

/// The facings a manifest draws, in its order; the west side is the east side flipped.
const DRAWN: [&str; 5] = ["S", "SE", "E", "NE", "N"];

/// How a projectile flies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flight {
    /// Arcing, in the air this many ticks whatever the distance (the Megabeast's crystal).
    Lobbed { ticks: u32 },
    /// Straight at the target, this many pixels a tick (the 2x2's horn, the 1x1's stone).
    Straight { px_per_tick: u32 },
}

/// One attack animation: how long it is, and the frame its hit lands or its shot leaves
/// at, by drawn facing.
#[derive(Clone, Debug, PartialEq)]
pub struct Swing {
    pub frames: u32,
    pub fps: u32,
    pub at: [u32; 5],
    /// The projectile it throws, by name, and how it flies.
    pub projectile: Option<(String, Flight)>,
}

/// A unit form: its name, whether it flies, its twin in the other medium, its circle,
/// and its attack animations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    pub name: String,
    pub air: bool,
    /// Its flying form, for a ground form, or its ground form, for a flying one.
    pub twin: Option<String>,
    /// Its circle's radius, in pixels.
    pub radius: u32,
    pub melee: Option<Swing>,
    pub ranged: Option<Swing>,
    pub special: Option<Swing>,
}

impl Form {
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
    FORMS.get_or_init(|| read().expect("the beetle manifests read"))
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
    for name in ["beetle1", "beetle1_air", "beetle2", "beetle2_air", "megabeast"] {
        let m = manifest(name)?;
        let air = match m.get("form").and_then(Value::as_str) {
            Some("ground") => false,
            Some("air") => true,
            other => return Err(format!("{name}: form {other:?}")),
        };
        let twin = m.get(if air { "ground_form" } else { "air_form" }).and_then(Value::as_str).map(str::to_string);
        let radius = num(&m, "radius").filter(|&r| r > 0).ok_or(format!("{name}: radius"))?;
        let mut form = Form { name: name.to_string(), air, twin, radius, ..Form::default() };
        for (anim, slot) in [("melee", &mut form.melee), ("ranged", &mut form.ranged), ("special", &mut form.special)] {
            let Some(a) = m.get(anim) else { continue };
            let frames = num(a, "frames").ok_or(format!("{name} {anim}: frames"))?;
            let fps = num(a, "fps").ok_or(format!("{name} {anim}: fps"))?;
            // The strike frame, the launch frame (one, or one per facing), or halfway.
            let key = if anim == "melee" { "strike" } else { "launch" };
            let at = match a.get(key) {
                Some(Value::Integer(n)) => [*n as u32; 5],
                Some(Value::Table(t)) => {
                    let mut at = [0; 5];
                    for (i, f) in DRAWN.iter().enumerate() {
                        at[i] = t.get(*f).and_then(Value::as_integer).ok_or(format!("{name} {anim}: {key} {f}"))? as u32;
                    }
                    at
                }
                _ if anim == "special" => [frames / 2; 5],
                _ => return Err(format!("{name} {anim}: {key}")),
            };
            let projectile = match a.get("projectile").and_then(Value::as_str) {
                Some(p) => {
                    let pm = manifest(p)?;
                    let flight = match pm.get("flight").and_then(Value::as_str) {
                        Some("lobbed") => Flight::Lobbed { ticks: num(&pm, "ticks").ok_or(format!("{p}: ticks"))? },
                        Some("straight") => Flight::Straight { px_per_tick: num(&pm, "speed").ok_or(format!("{p}: speed"))? },
                        other => return Err(format!("{p}: flight {other:?}")),
                    };
                    Some((p.to_string(), flight))
                }
                None => None,
            };
            *slot = Some(Swing { frames, fps, at, projectile });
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
    /// Ticks from the start of the animation to its strike or launch, facing that way, for a
    /// unit that attacks every `cooldown` ticks: an animation longer than that plays faster
    /// to fit.
    pub fn ticks_to(&self, facing: usize, cooldown: u32) -> u32 {
        let tps = TICKS_PER_SECOND;
        let at = (self.at[facing] * tps * 2 + self.fps) / (2 * self.fps);
        let whole = (self.frames * tps).div_ceil(self.fps);
        if cooldown > 0 && cooldown < whole { at * cooldown / whole } else { at }
    }
}

impl Flight {
    /// Ticks in the air over a distance in pixels.
    pub fn ticks(&self, px: i64) -> u32 {
        match *self {
            Flight::Lobbed { ticks } => ticks,
            Flight::Straight { px_per_tick } => (px.max(0) as u64).div_ceil(px_per_tick.max(1) as u64).max(1) as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beetles_say_when_their_attacks_land() {
        let forms = read().unwrap();
        assert_eq!(forms.len(), 5);
        // The 1x1 strikes at frame 4 of 8 at 10 a second: 0.4 s, 10 ticks.
        let b1 = form("beetle1", false);
        assert_eq!(b1.melee.as_ref().unwrap().ticks_to(0, 100), 10);
        // Its stone leaves at frame 5 and flies 20 px a tick.
        let r = b1.ranged.as_ref().unwrap();
        assert_eq!(r.ticks_to(0, 100), 12);
        assert_eq!(r.projectile, Some(("stone".into(), Flight::Straight { px_per_tick: 20 })));
        assert_eq!(Flight::Straight { px_per_tick: 20 }.ticks(192), 10);
        // The Megabeast's crystal leaves at frame 2 and is in the air 18 ticks, whatever the
        // distance.
        let m = form("megabeast", false).ranged.as_ref().unwrap();
        assert_eq!(m.ticks_to(2, 100), 5);
        assert_eq!(m.projectile.as_ref().unwrap().1.ticks(32), 18);
        // The 2x2's horn leaves at a frame that depends on its facing.
        let h = form("beetle2", false).ranged.as_ref().unwrap();
        assert_eq!((h.ticks_to(4, 100), h.ticks_to(3, 100)), (0, 5));
        // A special lands halfway.
        assert_eq!(b1.special.as_ref().unwrap().ticks_to(0, 100), 10);
        // An attack every 8 ticks plays the 20-tick swing faster: 10 * 8 / 20.
        assert_eq!(b1.melee.as_ref().unwrap().ticks_to(0, 8), 4);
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
