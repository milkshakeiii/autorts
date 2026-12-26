//! Point costs: the team value rules, draft 5 (Claude's draft of Henry's
//! 2026-12-06 rules, in `design/team-value-rules.md`).
//!
//! Every unit, building and research gets raw points from what it does. Its
//! resource cost, supply, build time and tech depth bring them down, and a
//! faction's team cost counts its items' points biggest first, each next one at
//! 2/3 of the weight before. Every number is a lever, in `data/points.toml`.
//!
//! Draft 5 adds what the economy and the clock ask for, which points alone
//! didn't hold (section 9 of the rules): a gatherer's own minimums
//! (`gatherer_floors`), a research's minimum cost (the research loop in
//! `report`), and how much a free design may start with (the start flags).
//! And three things in the formula itself, each from a team made to break it:
//! uneven defenses counted for more than their average (`toughness`), a unit's
//! research priced together (`report`), and range counted as far as an attack
//! can reach (`attack_value`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::data::{Ability, AreaShape, Attack, AttackType, BuffOn, BuildMode, Cost, Defenses, Deposit, Effect, Faction, Mana, Movement, Placement, Rules, Sharing, Stat, Targets, Unit};

pub const POINTS_TOML: &str = include_str!("../../../data/points.toml");

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fit {
    pub c: f64,
    pub hp: f64,
    pub dps: f64,
    pub spd: f64,
    #[serde(default)]
    pub rng: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shapes {
    pub splash: f64,
    pub cone: f64,
    pub line: f64,
    pub bounce: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityPoints {
    pub heal: f64,
    pub defensive_matrix: f64,
    pub slow_cloud: f64,
    pub poison_cloud: f64,
    pub lockdown: f64,
    pub deathtouch: f64,
    pub spell_attack: f64,
    pub emp: f64,
    pub stim: f64,
    pub detection: f64,
    pub invisibility_share: f64,
    pub invisibility_flat: f64,
    pub blink: f64,
    pub mana_burn: f64,
}

/// What enhanced attacks and buffs are worth: worked out from what they do to a unit's
/// combat points, so that any numbers can go in them.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RaiseLevers {
    /// How long armies fight, seconds: what a buff's time and an attack's mana are out of.
    pub fight: f64,
    /// Speed only for a fight counts this much of what it does all game (x its exponent).
    pub move_share: f64,
    /// Seconds of its damage that lifelink heals from, in a fight.
    pub lifelink_seconds: f64,
    /// Seconds of attacks that a health cost is paid for, in a fight.
    pub health_cost_seconds: f64,
    /// A typical ally: its raw points, its range and each of its defenses.
    pub ally_points: f64,
    pub ally_range: f64,
    pub ally_defense: f64,
    /// How many allies an area or an aura reaches: 1 + this x its radius^radius_exponent.
    pub allies_per_radius: f64,
    /// A buff on one ally goes on the one that makes the most of it: x this.
    pub ally_picked: f64,
    /// The range a buff is cast from at which it counts in full (x (range / this)^range_exponent).
    pub cast_range: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roles {
    pub gather_per_resource: f64,
    pub build_stays: f64,
    pub build_leaves: f64,
    pub build_used_up: f64,
    pub supply_per: f64,
    pub production_slot: f64,
    pub dropoff_per_resource: f64,
    pub on_node: f64,
    pub building_hp: f64,
    pub building_regen: f64,
    pub placement_coast: f64,
    pub placement_water: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlowRef {
    pub percent: f64,
    pub duration: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeakenRef {
    pub percent: f64,
    pub duration: f64,
    pub stacks: u32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatherLevers {
    pub trip_tiles: f64,
    pub share_bonus: f64,
    /// A gatherer's minimums (draft 5): the minimal kit's worker's cost,
    /// build time and supply, x its gathering speed / that worker's.
    pub worker_cost: f64,
    pub worker_time: f64,
    pub worker_supply: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spells {
    pub window: f64,
    pub range_exponent: f64,
    pub radius_exponent: f64,
    pub can_kill: f64,
    pub both_targets: f64,
    pub per_summon: f64,
}

/// The versions the abilities' and gathering's points were measured on.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub mana: Mana,
    pub stim_health: f64,
    pub worker_speed: f64,
    pub matter: Ability,
    pub energy: Ability,
    pub abilities: Vec<Ability>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Discounts {
    pub resource_per_point: f64,
    pub deeper: f64,
    pub resource_exponent: f64,
    pub supply_min_per_point: f64,
    pub supply_min_floor: f64,
    pub supply_exponent: f64,
    pub time_min_per_point: f64,
    pub time_min_floor: f64,
    pub time_exponent: f64,
    pub depth_step: f64,
    /// A research's minimum cost (draft 5): 1 resource per raw point it adds
    /// to this many resources' worth of the unit it helps most.
    pub research_army: f64,
}

/// The levers: `data/points.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levers {
    pub melee: Fit,
    pub ranged: Fit,
    pub scale: f64,
    pub ground_only: f64,
    pub air_only: f64,
    pub flying: f64,
    pub splash_per_tile: f64,
    pub shape: Shapes,
    pub range_cap: f64,
    pub toughness_mean: f64,
    pub melee_below: f64,
    pub min_range_per_tile: f64,
    pub special_damage: f64,
    pub radius_step: f64,
    pub sight_per_tile: f64,
    pub regen_per_hp_s: f64,
    pub building_speed: f64,
    pub slow_below: f64,
    pub still_speed: f64,
    pub effect_slow: f64,
    pub effect_weaken: f64,
    pub two_forms_share: f64,
    pub climb: f64,
    pub swim: f64,
    pub swim_only: f64,
    pub slow_ref: SlowRef,
    pub weaken_ref: WeakenRef,
    pub start_per_resource: f64,
    /// The most combat points a unit or building in play at the start may
    /// have (Henry, 2026-12-09: "restrict anything with a significant attack
    /// from starting in play").
    pub start_combat_most: f64,
    /// Socket mode: the share of its raw points each copy in play at the
    /// start counts in its socket (Henry, 2026-12-09).
    pub start_share: f64,
    /// The most a free design may have in play at the start (draft 5):
    /// gatherers whose speeds, each / the minimal kit's worker's, add up to
    /// `start_gatherers`; and of everything else, `start_rest` resources'
    /// worth, each thing counted at its minimum cost.
    pub start_gatherers: f64,
    pub start_rest: f64,
    pub ability: AbilityPoints,
    pub raises: RaiseLevers,
    pub roles: Roles,
    pub discounts: Discounts,
    pub abilities_allowed: Vec<u32>,
    pub team_ratio: f64,
    pub gather: GatherLevers,
    pub spells: Spells,
    pub reference: Reference,
}

impl Levers {
    pub fn parse(text: &str) -> Result<Levers, toml::de::Error> {
        toml::from_str(text)
    }

    /// The levers built into the game.
    pub fn standard() -> Levers {
        Levers::parse(POINTS_TOML).expect("data/points.toml parses")
    }

    /// What's left of the least a unit may cost, and the least time it may take, at this
    /// tech depth: 1 up to the first building, and less with every one past it.
    pub fn deep(&self, depth: u32) -> f64 {
        let step = self.discounts.deeper;
        (1.0 + step) / (1.0 + step * depth.max(1) as f64)
    }

    /// How many special abilities a unit at this tech depth may have; `None` for
    /// any number.
    pub fn abilities_allowed(&self, depth: u32) -> Option<u32> {
        self.abilities_allowed.get(depth as usize).copied()
    }
}

/// A finite number, or zero: points never come out as NaN or infinity, whatever
/// stats are typed in.
fn finite(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

// ---- Combat ----

/// How many times tougher its defenses make a unit. Against each kind of
/// attack it's 1 / (1 - defense), and the three are joined by a power mean
/// (`toughness_mean` in the levers; draft 5). At -1 that's draft 4's count, 1 /
/// (1 - the average defense), where a hole in the defenses cost nothing: a
/// unit that nothing but a special attack could hurt counted as three times as
/// tough. At 1 it's the plain average of the three, where a hole earns
/// nothing. It stands at 0, the geometric mean, between the two. However the
/// three are joined, defenses that are alike count the same.
pub fn toughness(l: &Levers, d: &Defenses) -> f64 {
    let one = |v: f64| 1.0 / (1.0 - v.clamp(0.0, crate::data::MOST_DEFENSE) / 100.0);
    let each = [one(d.melee), one(d.ranged), one(d.special)];
    let p = l.toughness_mean;
    if p.abs() < 1e-6 { (each[0] * each[1] * each[2]).cbrt() } else { (each.iter().map(|x| x.powf(p)).sum::<f64>() / 3.0).powf(1.0 / p) }
}

/// The speed a unit's fights count. At `slow_below` (k) and above, its own; under
/// it, with diminishing returns (Henry, 2026-12-19: "we should just have
/// diminishing returns below about 1"), down to `still_speed` (s) for a unit
/// that stands still: s + (k - s) * (v / k)^(k / (k - s)), which meets the speed
/// at k going the same way and levels off at 0. So every bit slower costs
/// less, and standing still least of all.
pub fn counted_speed(l: &Levers, speed: f64) -> f64 {
    let (k, v) = (l.slow_below, speed.max(0.0));
    if v >= k {
        return v;
    }
    let s = l.still_speed.clamp(0.0, k);
    if s >= k { k } else { s + (k - s) * (v / k).powf(k / (k - s)) }
}

/// What an area adds to an attack's value, as a logarithm.
fn area_factor(l: &Levers, area: &crate::data::Area) -> f64 {
    let mut r = area.radius;
    if let Some(full) = area.full_radius {
        r = full + (r - full) / 2.0;
    }
    let shape = match area.shape {
        AreaShape::Splash => l.shape.splash,
        AreaShape::Cone => l.shape.cone,
        AreaShape::Line => l.shape.line,
        AreaShape::Bounce => l.shape.bounce,
    };
    l.splash_per_tile * r * shape
}

/// The lab value of a unit fighting with one attack, before what it can hit.
#[allow(clippy::too_many_arguments)]
pub fn attack_value(l: &Levers, hp: f64, defenses: &Defenses, speed: f64, a: &Attack, flies: bool, radius: f64, sight: f64, regen: f64) -> f64 {
    let melee = a.range < l.melee_below;
    let mut dps = a.damage / a.cooldown;
    for e in &a.effects {
        if let Effect::Poison { damage, duration } = e {
            dps += damage / a.cooldown.max(*duration);
        }
    }
    let k = if melee { l.melee } else { l.ranged };
    // Lifelink is health it gets back in the fight: a share of what it deals to everything
    // it hits, which for an area is as many times its damage as the area counts for.
    let hits = a.area.as_ref().map_or(1.0, |area| (area_factor(l, area) / k.dps).exp());
    let heals: f64 = a.effects.iter().map(|e| if let Effect::Lifelink { percent } = e { percent / 100.0 } else { 0.0 }).sum();
    let hp = hp + heals * a.damage / a.cooldown * hits * l.raises.lifelink_seconds;
    let ehp = hp * toughness(l, defenses);
    let spd = counted_speed(l, speed);
    let mut v = k.c + k.hp * ehp.ln() + k.dps * dps.ln() + k.spd * spd.ln();
    if !melee {
        v += k.rng * a.range.min(l.range_cap).ln();
    }
    let mut v = v.exp();
    if flies {
        v *= l.flying;
    }
    if let Some(area) = &a.area {
        v *= area_factor(l, area).exp();
    }
    if a.min_range > 0.0 {
        v *= l.min_range_per_tile.powf(a.min_range);
    }
    if a.kind == AttackType::Special {
        v *= l.special_damage;
    }
    for e in &a.effects {
        match e {
            // Scaled from the reference's strength: percent, and the square
            // root of how long (and of the stacks).
            Effect::Slow { move_percent, attack_percent, duration } => {
                let r = l.slow_ref;
                v *= 1.0 + (l.effect_slow - 1.0) * ((move_percent + attack_percent) / 2.0 / r.percent) * (duration / r.duration).max(0.0).sqrt();
            }
            Effect::Weaken { defense_percent, attack_percent, duration, max_stacks } => {
                let r = l.weaken_ref;
                v *= 1.0
                    + (l.effect_weaken - 1.0)
                        * ((defense_percent + attack_percent) / 2.0 / r.percent)
                        * (duration / r.duration).max(0.0).sqrt()
                        * (*max_stacks as f64 / r.stacks as f64).sqrt();
            }
            // (Counted above, in its damage and its health.)
            Effect::Poison { .. } | Effect::Lifelink { .. } => {}
        }
    }
    v *= l.radius_step.powf((radius - 8.0) / 8.0);
    v *= l.sight_per_tile.powf(sight - 7.0);
    v *= l.regen_per_hp_s.powf(regen);
    finite(v)
}

/// Ground and air apart: the best attack against each, weighted as the lab found.
#[allow(clippy::too_many_arguments)]
pub fn combat_value(l: &Levers, hp: f64, defenses: &Defenses, speed: f64, attacks: &[Attack], flies: bool, radius: f64, sight: f64, regen: f64) -> f64 {
    let (mut ground, mut air) = (0.0f64, 0.0f64);
    for a in attacks {
        let v = attack_value(l, hp, defenses, speed, a, flies, radius, sight, regen);
        use crate::data::Targets::*;
        if matches!(a.targets, Ground | Both) {
            ground = ground.max(v);
        }
        if matches!(a.targets, Air | Both) {
            air = air.max(v);
        }
    }
    l.ground_only * ground + l.air_only * air
}

/// A unit's combat value, in lab units (not yet scaled to points).
pub fn unit_combat(l: &Levers, u: &Unit) -> f64 {
    let flies = u.movement.contains(&Movement::Fly);
    let radius = crate::art::form(&u.sprite, flies).radius as f64;
    let mut v = combat_value(l, u.health, &u.defenses, u.speed, &u.attacks, flies, radius, u.sight, u.health_regen);
    // Cliffs and water.
    let m = &u.movement;
    if m.contains(&Movement::Climb) {
        v *= l.climb;
    }
    if m.contains(&Movement::Swim) {
        v *= if m.contains(&Movement::Walk) || m.contains(&Movement::Climb) { l.swim } else { l.swim_only };
    }
    // A unit with a lifetime fights at most that long of a fight.
    if let Some(t) = u.lifetime {
        v *= (t / l.spells.window).clamp(0.0, 1.0);
    }
    v
}

/// How many times a fight lets it cast: from mana (half way between starting
/// and most, plus regeneration over the fight) and the cooldown.
fn casts(mana_cost: f64, cooldown: f64, mana: Option<&Mana>, window: f64) -> f64 {
    let by_cooldown = window / cooldown.max(0.05);
    if mana_cost <= 0.0 {
        return by_cooldown;
    }
    let Some(m) = mana else { return 0.0 };
    by_cooldown.min(((m.start + m.max) / 2.0 + m.regen * window) / mana_cost)
}

/// What an ability does in a fight. Only its size against the reference's
/// matters: what it does a cast, times casts, times range and radius.
fn power(l: &Levers, a: &Ability, mana: Option<&Mana>, health: f64, window: f64) -> f64 {
    let sp = &l.spells;
    let rf = |r: f64| r.max(0.25).powf(sp.range_exponent);
    let af = |r: f64| r.max(0.25).powf(sp.radius_exponent);
    let p = match a {
        Ability::Heal { health_per_mana, amount, cooldown, range, .. } => {
            let by_cooldown = amount * window / cooldown.max(0.05);
            let by_mana = mana.map_or(0.0, |m| ((m.start + m.max) / 2.0 + m.regen * window) * health_per_mana);
            by_cooldown.min(by_mana) * rf(*range)
        }
        Ability::Invisibility { mana_cost, duration, cooldown, .. } => match duration {
            None => 1.0,
            Some(d) => (casts(*mana_cost, *cooldown, mana, window) * d / window).min(1.0),
        },
        Ability::Stim { health_cost, mana_cost, attack_speed_percent, move_speed_percent, duration, cooldown, .. } => {
            let uptime = (casts(*mana_cost, *cooldown, mana, window) * duration / window).min(1.0);
            (attack_speed_percent + move_speed_percent) / 200.0 * uptime * (1.0 - health_cost / health.max(1.0)).max(0.0)
        }
        Ability::Lockdown { mana_cost, range, duration, cooldown, .. } => duration * casts(*mana_cost, *cooldown, mana, window) * rf(*range),
        Ability::DefensiveMatrix { mana_cost, range, absorbs, cooldown, .. } => absorbs * casts(*mana_cost, *cooldown, mana, window) * rf(*range),
        Ability::Emp { mana_cost, range, radius, cooldown, .. } => casts(*mana_cost, *cooldown, mana, window) * af(*radius) * rf(*range),
        Ability::PoisonCloud { mana_cost, range, radius, damage, can_kill, cooldown, .. } => {
            damage * casts(*mana_cost, *cooldown, mana, window) * af(*radius) * rf(*range) * if *can_kill { sp.can_kill } else { 1.0 }
        }
        Ability::SlowCloud { mana_cost, range, radius, move_percent, attack_percent, duration, cooldown, .. } => {
            (move_percent + attack_percent) / 200.0 * duration * casts(*mana_cost, *cooldown, mana, window) * af(*radius) * rf(*range)
        }
        Ability::SpellAttack { mana_cost, range, damage, cooldown, .. } => damage * casts(*mana_cost, *cooldown, mana, window) * rf(*range),
        Ability::Deathtouch { mana_cost, range, percent, targets, cooldown, summons, .. } => {
            percent / 100.0
                * casts(*mana_cost, *cooldown, mana, window)
                * rf(*range)
                * if *targets == Targets::Both { sp.both_targets } else { 1.0 }
                * (1.0 + sp.per_summon * summons.as_ref().map_or(0.0, |s| s.count as f64))
        }
        Ability::Blink { mana_cost, range, cooldown, .. } => casts(*mana_cost, *cooldown, mana, window) * range,
        Ability::ManaBurn { mana_cost, range, amount, damage_per_mana, cooldown, .. } => {
            // Half for the mana it takes, half for the damage.
            amount * (1.0 + damage_per_mana) / 2.0 * casts(*mana_cost, *cooldown, mana, window) * rf(*range)
        }
        Ability::Gather { .. } | Ability::Build { .. } | Ability::Detection { .. } | Ability::Transform { .. } => 1.0,
        // (Priced by what they do to combat: `ability_part`.)
        Ability::EnhancedAttack { .. } | Ability::Buff { .. } => 1.0,
    };
    finite(p)
}

/// An ability's power against the version its points were measured on.
fn power_ratio(l: &Levers, a: &Ability, mana: Option<&Mana>, health: f64, window: f64) -> f64 {
    let Some(r) = l.reference.abilities.iter().find(|r| std::mem::discriminant(*r) == std::mem::discriminant(a)) else { return 1.0 };
    let reference = power(l, r, Some(&l.reference.mana), l.reference.stim_health, l.spells.window);
    if reference <= 0.0 { 1.0 } else { finite(power(l, a, mana, health, window) / reference) }
}

/// Resources a second a worker gathers, counting the trip for carrying back,
/// and more for being able to share a node.
fn gather_rate(l: &Levers, a: &Ability, speed: f64) -> f64 {
    let Ability::Gather { sharing, max_per_node, deposit, amount, time, rate, .. } = a else { return 0.0 };
    let base = match deposit {
        Deposit::CarryBack => amount.unwrap_or(0.0) / (time.unwrap_or(0.0) + 2.0 * l.gather.trip_tiles / speed.max(0.1)).max(0.05),
        Deposit::Instant => rate.unwrap_or(0.0),
    };
    let share = match sharing {
        Sharing::OnePerNode => 1.0,
        Sharing::MultiplesOk => 1.0 + l.gather.share_bonus * (1.0 - max_per_node.map_or(0.0, |n| 1.0 / n.max(1) as f64)),
    };
    finite(base * share)
}

/// The reference a gathering ability is measured against: the minimal kit's
/// worker's, for the same resource.
fn gather_reference<'a>(l: &'a Levers, a: &Ability) -> Option<&'a Ability> {
    match a {
        Ability::Gather { resource: crate::data::Resource::Matter, .. } => Some(&l.reference.matter),
        Ability::Gather { resource: crate::data::Resource::Energy, .. } => Some(&l.reference.energy),
        _ => None,
    }
}

/// How fast a unit gathers / how fast the minimal kit's worker does, for
/// whichever resource it gathers fastest. 0 for a unit that doesn't gather.
pub fn gather_ratio(l: &Levers, u: &Unit) -> f64 {
    let mut ratio = 0.0f64;
    for a in &u.abilities {
        let Some(reference) = gather_reference(l, a) else { continue };
        let r0 = gather_rate(l, reference, l.reference.worker_speed);
        if r0 > 0.0 {
            ratio = ratio.max(gather_rate(l, a, u.speed) / r0);
        }
    }
    finite(ratio)
}

/// A gatherer's minimums (draft 5): the minimal kit's worker's cost, build
/// time and supply, x how fast it gathers / how fast that worker does. The
/// supply is in whole half-steps, rounded down, so a worker a little quicker
/// than the kit's doesn't take half as much again.
pub fn gatherer_floors(l: &Levers, u: &Unit) -> Floors {
    let ratio = gather_ratio(l, u);
    Floors { resources: finite(l.gather.worker_cost * ratio), time: finite(l.gather.worker_time * ratio), supply: finite((l.gather.worker_supply * ratio * 2.0 + 1e-9).floor() / 2.0), spread: false }
}

// ---- A faction's tech tree ----

/// What the rules need to know about a faction's wires.
pub struct Tree<'a> {
    pub f: &'a Faction,
    /// Research id → the research and the building it's at.
    research: BTreeMap<&'a str, (&'a crate::data::Research, &'a str)>,
    /// Buildings in play at the start.
    start: BTreeSet<&'a str>,
    /// Unit → the buildings that train it.
    trainers: BTreeMap<&'a str, Vec<&'a str>>,
    /// Free forms (siege mode, burrowed): form → the unit it's a form of, in
    /// the faction's order.
    pub form_of: Vec<(&'a str, &'a str)>,
    /// Paid transforms: unit → the unit it comes from, and the research needed.
    pub comes_from: BTreeMap<&'a str, (&'a str, Option<&'a str>)>,
    /// Upgrades: building → the building it's upgraded from.
    pub upgraded_from: BTreeMap<&'a str, &'a str>,
}

impl<'a> Tree<'a> {
    pub fn new(f: &'a Faction) -> Tree<'a> {
        let mut research = BTreeMap::new();
        for b in &f.buildings {
            for r in &b.research {
                research.insert(r.id.as_str(), (r, b.id.as_str()));
            }
        }
        let start = f.buildings.iter().filter(|b| b.start_count > 0).map(|b| b.id.as_str()).collect();
        let mut trainers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for b in &f.buildings {
            for t in &b.trains {
                trainers.entry(t.as_str()).or_default().push(b.id.as_str());
            }
        }
        let mut form_of: Vec<(&str, &str)> = Vec::new();
        let mut comes_from = BTreeMap::new();
        for u in &f.units {
            for ab in &u.abilities {
                let Ability::Transform { into, research, .. } = ab else { continue };
                for to in into {
                    let Some(t) = f.unit(to) else { continue };
                    let back = t.abilities.iter().any(|a2| matches!(a2, Ability::Transform { into, .. } if into.contains(&u.id)));
                    let free = t.cost.total() == 0;
                    if back && free {
                        form_of.retain(|(x, _)| *x != to.as_str());
                        form_of.push((to.as_str(), u.id.as_str()));
                    } else if !back && !free {
                        comes_from.insert(to.as_str(), (u.id.as_str(), research.as_deref()));
                    }
                }
            }
        }
        let mut upgraded_from = BTreeMap::new();
        for b in &f.buildings {
            for u in &b.upgrades {
                upgraded_from.entry(u.as_str()).or_insert(b.id.as_str());
            }
        }
        Tree { f, research, start, trainers, form_of, comes_from, upgraded_from }
    }

    /// A free form, summon or merge, which goes with the unit it comes from:
    /// one that costs nothing and isn't trained or in play at the start. (A
    /// trained unit that costs nothing is under its minimum, not free.)
    pub fn free(&self, u: &crate::data::Unit) -> bool {
        u.cost.total() == 0 && u.start_count == 0 && !self.trainers.contains_key(u.id.as_str())
    }

    /// Every building these need, with what those need in turn.
    pub fn closure<'b>(&self, needed: impl IntoIterator<Item = &'b str>) -> BTreeSet<&'a str> {
        let mut out = BTreeSet::new();
        let mut todo: Vec<String> = needed.into_iter().map(str::to_string).collect();
        while let Some(b) = todo.pop() {
            let Some(bld) = self.f.building(&b) else { continue };
            if !out.insert(bld.id.as_str()) {
                continue;
            }
            todo.extend(bld.requires.iter().cloned());
            // An upgraded building needs the one it's upgraded from.
            if let Some(p) = self.upgraded_from.get(bld.id.as_str()) {
                todo.push(p.to_string());
            }
        }
        out
    }

    /// The buildings and research a unit needs, along the cheapest way to it.
    pub fn unit_needs(&self, uid: &str) -> (BTreeSet<&'a str>, BTreeSet<&'a str>) {
        self.unit_needs_guarded(uid, 0)
    }

    fn unit_needs_guarded(&self, uid: &str, depth: u32) -> (BTreeSet<&'a str>, BTreeSet<&'a str>) {
        let Some(u) = self.f.unit(uid) else { return Default::default() };
        if let Some(&(src, res)) = self.comes_from.get(uid)
            && depth < 16
        {
            let (mut blds, mut rs) = self.unit_needs_guarded(src, depth + 1);
            blds.extend(self.closure(u.requires.iter().map(String::as_str)));
            if let Some(res) = res
                && let Some(&(r, at)) = self.research.get(res)
            {
                blds.extend(self.closure(std::iter::once(at).chain(r.requires.iter().map(String::as_str))));
                rs.insert(r.id.as_str());
            }
            return (blds, rs);
        }
        let options: Vec<BTreeSet<&str>> = self
            .trainers
            .get(uid)
            .map(|ts| ts.iter().map(|t| self.closure(std::iter::once(*t).chain(u.requires.iter().map(String::as_str)))).collect())
            .unwrap_or_default();
        let best = options.into_iter().min_by(|a, b| {
            let (na, nb) = (a.difference(&self.start).count(), b.difference(&self.start).count());
            na.cmp(&nb).then_with(|| a.iter().cmp(b.iter()))
        });
        (best.unwrap_or_default(), BTreeSet::new())
    }

    /// A unit's tech depth: the buildings it needs that aren't in play at the
    /// start, plus the research that unlocks it.
    pub fn unit_depth(&self, uid: &str) -> u32 {
        let (blds, rs) = self.unit_needs(uid);
        (blds.difference(&self.start).count() + rs.len()) as u32
    }

    pub fn building_depth(&self, bid: &str) -> u32 {
        self.closure([bid]).difference(&self.start).count() as u32
    }

    /// A paid transform's cost and time include the unit it comes from.
    pub fn full_cost(&self, uid: &str) -> (Cost, f64) {
        let mut cost = Cost::default();
        let mut time = 0.0;
        let mut at = uid;
        for _ in 0..16 {
            let Some(u) = self.f.unit(at) else { break };
            cost.matter = cost.matter.saturating_add(u.cost.matter);
            cost.energy = cost.energy.saturating_add(u.cost.energy);
            time += u.build_time;
            match self.comes_from.get(at) {
                Some(&(src, _)) => at = src,
                None => break,
            }
        }
        (cost, time)
    }

    /// Where a research is: the research and its building.
    pub fn research(&self, rid: &str) -> Option<(&'a crate::data::Research, &'a str)> {
        self.research.get(rid).copied()
    }
}

/// Abilities that count toward the limit by depth. Henry: basic attacks and
/// gathering don't count; Claude's reading: building doesn't either.
pub fn special_abilities(u: &Unit) -> usize {
    u.abilities.iter().filter(|a| !a.is_worker_ability()).count()
}

/// A copy of a unit with a research's stat changes made, `levels` times.
pub fn apply_research(u: &Unit, r: &crate::data::Research, levels: u32) -> Unit {
    let mut u = u.clone();
    for e in &r.effects {
        if !e.units.contains(&u.id) {
            continue;
        }
        let add = e.add * levels as f64;
        match e.stat {
            Stat::Damage => u.attacks.iter_mut().for_each(|a| a.damage += add),
            // Range research doesn't lengthen melee (Henry, 2026-12-09).
            Stat::Range => u.attacks.iter_mut().filter(|a| a.kind != crate::data::AttackType::Melee).for_each(|a| a.range = (a.range + add).min(crate::data::MOST_RANGE.max(a.range))),
            Stat::Defense => {
                let d = &mut u.defenses;
                d.melee = (d.melee + add).min(crate::data::MOST_DEFENSE);
                d.ranged = (d.ranged + add).min(crate::data::MOST_DEFENSE);
                d.special = (d.special + add).min(crate::data::MOST_DEFENSE);
            }
            Stat::Speed => u.speed += add,
            Stat::Sight => u.sight += add,
            Stat::AttackSpeedPercent => u.attacks.iter_mut().for_each(|a| a.cooldown /= 1.0 + add / 100.0),
            Stat::MaxMana => {
                if let Some(m) = &mut u.mana {
                    m.max += add;
                }
            }
        }
    }
    u
}

/// How much more a unit is worth in combat with a buff's raises, as a share: each number
/// counts as it does in a unit's own combat value. `melee` is whether it fights in melee.
fn raise_gain(l: &Levers, r: &crate::data::Raises, melee: bool, defenses: &Defenses, range: f64) -> f64 {
    let k = if melee { l.melee } else { l.ranged };
    let up = |percent: f64| 1.0 + percent / 100.0;
    let more = |d: f64, x: f64| (d + x).min(crate::data::MOST_DEFENSE.max(d));
    let tougher = Defenses {
        melee: more(defenses.melee, r.melee_defense),
        ranged: more(defenses.ranged, r.ranged_defense),
        special: more(defenses.special, r.special_defense),
    };
    let mut v = (up(r.damage_percent) * up(r.attack_speed_percent)).powf(k.dps)
        * up(r.move_speed_percent).powf(k.spd * l.raises.move_share)
        * (toughness(l, &tougher) / toughness(l, defenses)).powf(k.hp)
        * l.regen_per_hp_s.powf(r.health_regen);
    if !melee && range > 0.0 {
        v *= ((range + r.attack_range).min(l.range_cap) / range.min(l.range_cap)).max(1.0).powf(k.rng);
    }
    v - 1.0
}

/// A buff's points: how much more its raises make the units it's on worth, for as much of
/// a fight as they have it. On its caster that's a share of its own combat; on others, of
/// a typical ally's (`RaiseLevers`), half of them fighting in melee.
fn buff_points(l: &Levers, u: &Unit, a: &Ability, combat: f64, window: f64) -> f64 {
    let Ability::Buff { on, raises, mana_cost, range, radius, duration, cooldown, .. } = a else { return 0.0 };
    let w = &l.raises;
    let fight = window.min(w.fight);
    let on_for = |most: f64| (casts(*mana_cost, cooldown.max(0.5), u.mana.as_ref(), fight) * duration.min(fight) / fight).min(most);
    let ally = {
        let d = Defenses { melee: w.ally_defense, ranged: w.ally_defense, special: w.ally_defense };
        w.ally_points * (raise_gain(l, raises, true, &d, w.ally_range) + raise_gain(l, raises, false, &d, w.ally_range)) / 2.0
    };
    let reached = 1.0 + w.allies_per_radius * radius.max(0.0).powf(l.spells.radius_exponent);
    let far = if *range > 0.0 { (range.max(0.25) / w.cast_range).powf(l.spells.range_exponent) } else { 1.0 };
    finite(match on {
        BuffOn::Myself => {
            let range = u.attacks.iter().map(|a| a.range).fold(0.0, f64::max);
            combat * raise_gain(l, raises, range < l.melee_below, &u.defenses, range) * on_for(1.0)
        }
        // (Several at once, as long as it can keep casting.)
        BuffOn::Ally => ally * w.ally_picked * on_for(f64::INFINITY) * far,
        BuffOn::Area => ally * reached * on_for(1.0) * far,
        BuffOn::Aura => ally * reached,
    })
}

/// An enhanced attack's points: what it adds to the unit's combat, for the share of its
/// attacks that it can pay for. The health it pays comes off its own.
fn enhanced_points(l: &Levers, u: &Unit, a: &Ability, combat: f64, window: f64) -> f64 {
    let Ability::EnhancedAttack { mana_cost, health_cost, damage_percent, effects, .. } = a else { return 0.0 };
    let quickest = u.attacks.iter().map(|a| a.cooldown).fold(f64::INFINITY, f64::min);
    if !quickest.is_finite() {
        return 0.0;
    }
    let fight = window.min(l.raises.fight);
    let paid = if *mana_cost > 0.0 { (casts(*mana_cost, quickest, u.mana.as_ref(), fight) / attacks_in(fight, quickest)).min(1.0) } else { 1.0 };
    let before = unit_combat(l, u);
    let mut with = u.clone();
    with.health = (u.health - health_cost * attacks_in(l.raises.health_cost_seconds, quickest)).max(1.0);
    for a in &mut with.attacks {
        a.damage *= 1.0 + damage_percent / 100.0;
        a.effects.extend(effects.iter().cloned());
    }
    if before <= 0.0 {
        return 0.0;
    }
    finite(combat * (unit_combat(l, &with) / before - 1.0) * paid).max(0.0)
}

/// How many attacks fit in so many seconds.
fn attacks_in(seconds: f64, cooldown: f64) -> f64 {
    seconds / cooldown.max(0.05)
}

/// Points from abilities and from roles, added to the combat part: (roles, abilities).
/// One ability's points, as (roles, abilities): gathering and building are
/// roles, the rest abilities. `combat` is the unit's combat points.
pub fn ability_part(l: &Levers, u: &Unit, a: &Ability, combat: f64) -> (f64, f64) {
    let p = &l.ability;
    // A unit with a lifetime gets at most that long of a fight.
    let window = u.lifetime.map_or(l.spells.window, |t| t.clamp(0.0, l.spells.window));
    // Its numbers count: x its power / the reference's.
    let k = power_ratio(l, a, u.mana.as_ref(), u.health, window);
    match a {
        Ability::Gather { .. } => {
            let reference = gather_reference(l, a).expect("a gathering ability has a reference");
            let r0 = gather_rate(l, reference, l.reference.worker_speed);
            let r1 = gather_rate(l, a, u.speed);
            (l.roles.gather_per_resource * if r0 > 0.0 { r1 / r0 } else { 1.0 }, 0.0)
        }
        Ability::Build { mode, .. } => (
            match mode {
                BuildMode::Stays => l.roles.build_stays,
                BuildMode::Leaves => l.roles.build_leaves,
                BuildMode::UsedUp => l.roles.build_used_up,
            },
            0.0,
        ),
        Ability::Invisibility { .. } => (0.0, (p.invisibility_share * combat + p.invisibility_flat) * k),
        Ability::Transform { .. } => (0.0, 0.0), // free forms are in combat; paid ones are units of their own
        Ability::Detection { .. } => (0.0, p.detection),
        Ability::Stim { .. } => (0.0, p.stim * k),
        Ability::Heal { .. } => (0.0, p.heal * k),
        Ability::Lockdown { .. } => (0.0, p.lockdown * k),
        Ability::DefensiveMatrix { .. } => (0.0, p.defensive_matrix * k),
        Ability::Emp { .. } => (0.0, p.emp * k),
        Ability::PoisonCloud { .. } => (0.0, p.poison_cloud * k),
        Ability::SlowCloud { .. } => (0.0, p.slow_cloud * k),
        Ability::SpellAttack { .. } => (0.0, p.spell_attack * k),
        Ability::Deathtouch { .. } => (0.0, p.deathtouch * k),
        Ability::Blink { .. } => (0.0, p.blink * k),
        Ability::ManaBurn { .. } => (0.0, p.mana_burn * k),
        Ability::Buff { .. } => (0.0, buff_points(l, u, a, combat, window)),
        Ability::EnhancedAttack { .. } => (0.0, enhanced_points(l, u, a, combat, window)),
    }
}

/// Points from abilities and from roles, added to the combat part: (roles, abilities).
fn ability_points(l: &Levers, u: &Unit, combat: f64, researched: &BTreeSet<&str>) -> (f64, f64) {
    let (mut roles, mut ab) = (0.0, 0.0);
    for a in &u.abilities {
        if let Some(r) = a.research()
            && !researched.contains(r)
        {
            continue;
        }
        let (r, b) = ability_part(l, u, a, combat);
        roles += r;
        ab += b;
    }
    roles += l.roles.supply_per * u.supply_provided;
    (roles, ab)
}

/// A unit's raw points, split into combat, abilities and roles. Free forms count
/// as the better form. `researched` unlocks abilities; `applied` makes stat
/// changes.
pub fn unit_raw(l: &Levers, tree: &Tree, uid: &str, researched: &BTreeSet<&str>, applied: &[(&crate::data::Research, u32)]) -> (f64, f64, f64) {
    let Some(base) = tree.f.unit(uid) else { return (0.0, 0.0, 0.0) };
    let mut u = base.clone();
    for (r, lv) in applied {
        u = apply_research(&u, r, *lv);
    }
    let mut combat = unit_combat(l, &u);
    let forms: Vec<&str> = tree.form_of.iter().filter(|(_, of)| *of == uid).map(|(f, _)| *f).collect();
    for fid in &forms {
        let Some(fu) = tree.f.unit(fid) else { continue };
        let mut fu = fu.clone();
        for (r, lv) in applied {
            fu = apply_research(&fu, r, *lv);
        }
        combat = combat.max(unit_combat(l, &fu)) * (1.0 + l.two_forms_share);
    }
    combat *= l.scale;
    let (roles, mut ab) = ability_points(l, &u, combat, researched);
    for fid in &forms {
        if let Some(fu) = tree.f.unit(fid) {
            ab += ability_points(l, fu, combat, researched).1;
        }
    }
    (combat, ab, roles)
}

// ---- Discounts ----

/// Where something breaks a rule, or a note about it.
#[derive(Debug, Clone, PartialEq)]
pub enum Flag {
    /// Costs less matter than its minimum.
    Matter { have: u32, min: f64 },
    Energy { have: u32, min: f64 },
    Supply { have: f64, min: f64 },
    Time { have: f64, min: f64 },
    /// A building's HP under its minimum: its build time is its HP x the rules'
    /// seconds per HP, so the build-time minimum is a minimum HP (Henry,
    /// 2026-12-07: "simpler to the same effect").
    Hp { have: f64, min: f64 },
    /// More special abilities than its depth allows.
    Abilities { have: u32, allowed: u32, depth: u32 },
    /// In play at the start, with more combat points than that allows.
    FightsAtStart { combat: f64, most: f64 },
    /// A gatherer in play at the start, on a free design whose gatherers
    /// start out gathering faster than is allowed (draft 5): their speeds,
    /// each / the minimal kit's worker's, added up.
    StartGathers { speed: f64, most: f64 },
    /// In play at the start, on a free design that starts with more
    /// besides its gatherers than is allowed (draft 5): each thing at its
    /// minimum cost.
    StartTooBig { worth: f64, most: f64 },
    /// A note: in play from the start.
    StartsInPlay,
    /// A note: research that unlocks a unit, priced with the unit.
    UnlocksUnit,
    /// A note: research whose effects aren't priced.
    ImprovesNothing,
}

impl Flag {
    /// Whether it breaks a rule, rather than being a note.
    pub fn breaks_rule(&self) -> bool {
        !matches!(self, Flag::StartsInPlay | Flag::UnlocksUnit | Flag::ImprovesNothing)
    }
}

impl std::fmt::Display for Flag {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Flag::Matter { have, min } => write!(f, "matter {have} < {min:.0}"),
            Flag::Energy { have, min } => write!(f, "energy {have} < {min:.0}"),
            Flag::Supply { have, min } => write!(f, "supply {have} < {min:.2}"),
            Flag::Time { have, min } => write!(f, "time {have:.1}s < {min:.1}s"),
            Flag::Hp { have, min } => write!(f, "HP {have:.0} < {min:.0}"),
            Flag::Abilities { have, allowed, depth } => write!(f, "{have} special abilities, {allowed} allowed at depth {depth}"),
            Flag::FightsAtStart { combat, most } => write!(f, "starts in play with combat {combat:.0} > {most:.0}"),
            Flag::StartGathers { speed, most } => write!(f, "the team starts out gathering as fast as {speed:.1} plain workers > {most:.1}"),
            Flag::StartTooBig { worth, most } => write!(f, "besides gatherers, the team starts with {worth:.0} resources' worth in play > {most:.0}"),
            Flag::StartsInPlay => write!(f, "starts in play"),
            Flag::UnlocksUnit => write!(f, "unlocks a unit (priced with the unit)"),
            Flag::ImprovesNothing => write!(f, "improves nothing priced yet"),
        }
    }
}

/// The discounts: their product, each one (resources, supply, time, depth), and
/// the minimum matter and energy.
#[derive(Debug, Clone, PartialEq)]
pub struct Discount {
    pub mult: f64,
    pub parts: [f64; 4],
    pub min_matter: f64,
    pub min_energy: f64,
    pub min_supply: Option<f64>,
    pub min_time: f64,
}

/// Minimums that don't come from an item's own points (draft 5): a
/// gatherer's, from how fast it gathers, and a research's, from the army it
/// improves. Each is used if it's more than the minimum from the points.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Floors {
    /// Matter and energy together.
    pub resources: f64,
    pub supply: f64,
    pub time: f64,
    /// Whether what `resources` adds is spread over matter and energy in the
    /// proportion of the minimums from the points (research), or is all
    /// matter (a gatherer).
    pub spread: bool,
}

/// `deep` is what's left of its least cost and time for its depth: `Levers::deep` for
/// a unit, 1 for buildings and research. `supply` is `None` for buildings and research,
/// and for units that give supply (Claude's reading: a supply giver isn't held to a
/// supply minimum).
#[allow(clippy::too_many_arguments)]
pub fn discounts(l: &Levers, raw: f64, ab_raw: f64, deep: f64, cost: Cost, supply: Option<f64>, time: f64, depth: u32, floors: &Floors, flags: &mut Vec<Flag>) -> Discount {
    let d = &l.discounts;
    let mut min_matter = (raw - ab_raw) * d.resource_per_point * deep;
    let mut min_energy = ab_raw * d.resource_per_point * deep;
    let from_points = min_matter + min_energy;
    if floors.resources > from_points {
        if floors.spread && from_points > 0.0 {
            let k = floors.resources / from_points;
            min_matter *= k;
            min_energy *= k;
        } else {
            min_matter += floors.resources - from_points;
        }
    }
    let total_min = min_matter + min_energy;
    let total = cost.total() as f64;
    // Costs are whole numbers: under the minimum means under it once rounded.
    if (cost.matter as f64) < min_matter.round() {
        flags.push(Flag::Matter { have: cost.matter, min: min_matter });
    }
    if (cost.energy as f64) < min_energy.round() {
        flags.push(Flag::Energy { have: cost.energy, min: min_energy });
    }
    let d_res = if total > 0.0 { (total_min / total).powf(d.resource_exponent).min(1.0) } else { 1.0 };
    let mut d_sup = 1.0;
    let mut min_supply = None;
    if let Some(supply) = supply {
        let s_min = d.supply_min_floor.max(raw * d.supply_min_per_point).max(floors.supply);
        min_supply = Some(s_min);
        if supply + 1e-9 < s_min {
            flags.push(Flag::Supply { have: supply, min: s_min });
        } else if supply > 0.0 {
            d_sup = (s_min / supply).powf(d.supply_exponent);
        }
    }
    let t_min = d.time_min_floor.max(raw * d.time_min_per_point * deep).max(floors.time);
    let mut d_time = 1.0;
    if time + 1e-9 < t_min {
        flags.push(Flag::Time { have: time, min: t_min });
    } else if time > 0.0 {
        d_time = (t_min / time).powf(d.time_exponent);
    }
    let d_depth = 1.0 / (1.0 + d.depth_step * depth as f64);
    let parts = [finite(d_res), finite(d_sup), finite(d_time), finite(d_depth)];
    Discount { mult: parts.iter().product(), parts, min_matter, min_energy, min_supply, min_time: t_min }
}

// ---- A whole faction ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Unit,
    Building,
    Research,
}

/// One item's points.
#[derive(Debug, Clone)]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub combat: f64,
    pub abilities: f64,
    pub roles: f64,
    /// Raw points: combat + abilities + roles (for research, what it adds).
    pub raw: f64,
    pub depth: u32,
    pub discount: Discount,
    pub cost: Cost,
    pub supply: Option<f64>,
    pub time: f64,
    /// Points after the discounts.
    pub points: f64,
    /// Socket mode: what its copies in play at the start add to its socket
    /// (Henry, 2026-12-09), since they never pay its price: each counts a
    /// share of its raw points (the levers' start_share).
    pub starting: f64,
    pub flags: Vec<Flag>,
    /// Research: the units it improves.
    pub touched: Vec<String>,
    /// Research levels.
    pub levels: u32,
}

impl Item {
    pub fn breaks_rules(&self) -> bool {
        self.flags.iter().any(Flag::breaks_rule)
    }

    /// What it counts for in its socket: its points and its starting copies.
    pub fn socket_points(&self) -> f64 {
        self.points + self.starting
    }
}

/// What copies in play at the start add to a socket, and whether they fight
/// more than that allows.
fn in_play_at_start(l: &Levers, start: u32, raw: f64, combat: f64, flags: &mut Vec<Flag>) -> f64 {
    if start == 0 {
        return 0.0;
    }
    // As shown, in whole points (the real SCV's 15.5 is 15).
    if combat.round() > l.start_combat_most {
        flags.push(Flag::FightsAtStart { combat, most: l.start_combat_most });
    }
    finite(start as f64 * l.start_share * raw)
}

/// Every item's points, and the team cost.
#[derive(Debug, Clone)]
pub struct Report {
    pub items: Vec<Item>,
    /// The team cost: the items' part and the start's.
    pub team: f64,
    /// The items, biggest first, each at 2/3 the weight of the one before.
    pub team_items: f64,
    /// What's in play at the start, by what it would cost to buy (Henry,
    /// 2026-12-07: "a cost added to the team points directly").
    pub team_start: f64,
    /// How fast the gatherers in play at the start gather, in the minimal
    /// kit's workers; and what else is in play at the start, in resources,
    /// each thing at its minimum cost.
    pub start_gathers: f64,
    pub start_rest: f64,
}

impl Report {
    pub fn item(&self, kind: Kind, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.kind == kind && i.id == id)
    }

    /// Items by points, biggest first, with the weight each counts at in the
    /// team cost.
    pub fn ranked(&self, l: &Levers) -> Vec<(&Item, f64)> {
        let mut v: Vec<&Item> = self.items.iter().collect();
        v.sort_by(|a, b| b.points.total_cmp(&a.points));
        v.into_iter().enumerate().map(|(i, it)| (it, l.team_ratio.powi(i as i32))).collect()
    }
}

/// Prices a faction.
pub fn report(l: &Levers, f: &Faction, rules: &Rules) -> Report {
    let tree = Tree::new(f);
    let none = BTreeSet::new();
    let mut items = Vec::new();
    for u in &f.units {
        if tree.free(u) {
            continue; // free forms and summons go with their unit
        }
        let depth = tree.unit_depth(&u.id);
        let (combat, ab, roles) = unit_raw(l, &tree, &u.id, &none, &[]);
        let raw = combat + ab + roles;
        let supply = if u.supply_provided > 0.0 { None } else { Some(u.supply) };
        let (cost, time) = tree.full_cost(&u.id);
        let mut flags = Vec::new();
        let discount = discounts(l, raw, ab, l.deep(depth), cost, supply, time, depth, &gatherer_floors(l, u), &mut flags);
        let n_sp = special_abilities(u) as u32;
        if let Some(allowed) = l.abilities_allowed(depth)
            && n_sp > allowed
        {
            flags.push(Flag::Abilities { have: n_sp, allowed, depth });
        }
        let points = finite(raw * discount.mult);
        let starting = in_play_at_start(l, u.start_count, raw, combat, &mut flags);
        items.push(Item {
            kind: Kind::Unit,
            id: u.id.clone(),
            name: u.name.clone(),
            combat,
            abilities: ab,
            roles,
            raw,
            depth,
            discount,
            cost,
            supply: Some(u.supply),
            time,
            points,
            starting,
            flags,
            touched: Vec::new(),
            levels: 1,
        });
    }
    // Whether a building trains anything, its own or kept from the building
    // it's upgraded from.
    let trains = |id: &str| -> bool {
        let mut at = id;
        for _ in 0..=f.buildings.len() {
            if f.building(at).is_some_and(|b| !b.trains.is_empty()) {
                return true;
            }
            match tree.upgraded_from.get(at) {
                Some(p) => at = p,
                None => break,
            }
        }
        false
    };
    for b in &f.buildings {
        let (mut combat, mut roles, mut ab) = building_parts(l, rules, b, trains(&b.id));
        // An upgrade counts for what it adds to the building it's upgraded
        // from, which it takes the place of.
        if let Some(p) = tree.upgraded_from.get(b.id.as_str()).and_then(|p| f.building(p)) {
            let (pc, pr, pa) = building_parts(l, rules, p, trains(&p.id));
            (combat, roles, ab) = ((combat - pc).max(0.0), (roles - pr).max(0.0), (ab - pa).max(0.0));
        }
        let raw = combat + roles + ab;
        let depth = tree.building_depth(&b.id);
        let time = b.hp * rules.building_seconds_per_hp;
        let mut flags = Vec::new();
        let discount = discounts(l, raw, ab, 1.0, b.cost, None, time, depth, &Floors::default(), &mut flags);
        for fl in &mut flags {
            if let Flag::Time { min, .. } = *fl {
                *fl = Flag::Hp { have: b.hp, min: min / rules.building_seconds_per_hp };
            }
        }
        if b.start_count > 0 {
            flags.push(Flag::StartsInPlay);
        }
        let points = finite(raw * discount.mult);
        let starting = in_play_at_start(l, b.start_count, raw, combat, &mut flags);
        items.push(Item {
            kind: Kind::Building,
            id: b.id.clone(),
            name: b.name.clone(),
            combat,
            abilities: ab,
            roles,
            raw,
            depth,
            discount,
            cost: b.cost,
            supply: None,
            time,
            points,
            starting,
            flags,
            touched: Vec::new(),
            levels: 1,
        });
    }
    // What's in play at the start. A free design may start with no more
    // than the levers allow (draft 5): its gatherers by how fast they gather,
    // everything else by its minimum cost. What's over breaks the rule. (A
    // template fixes how many of each start in play, so its teams aren't
    // held to it.)
    let starts: Vec<(u32, f64)> = items
        .iter()
        .map(|i| match i.kind {
            Kind::Unit => f.unit(&i.id).map_or((0, 0.0), |u| (u.start_count, gather_ratio(l, u))),
            Kind::Building => (f.building(&i.id).map_or(0, |b| b.start_count), 0.0),
            Kind::Research => (0, 0.0),
        })
        .collect();
    let start_gathers: f64 = starts.iter().map(|&(n, ratio)| n as f64 * ratio).sum();
    let start_rest: f64 = items.iter().zip(&starts).filter(|(_, s)| s.1 == 0.0).map(|(i, s)| s.0 as f64 * (i.discount.min_matter + i.discount.min_energy)).sum();
    let socketed = f.faction.template.is_some() || f.units.iter().any(|u| u.socket.is_some()) || f.buildings.iter().any(|b| b.socket.is_some() || b.research.iter().any(|r| r.socket.is_some()));
    if !socketed {
        for (i, &(n, ratio)) in starts.iter().enumerate() {
            if n > 0 && ratio > 0.0 && start_gathers > l.start_gatherers + 1e-9 {
                items[i].flags.push(Flag::StartGathers { speed: start_gathers, most: l.start_gatherers });
            }
            if n > 0 && ratio == 0.0 && start_rest.round() > l.start_rest {
                items[i].flags.push(Flag::StartTooBig { worth: start_rest, most: l.start_rest });
            }
        }
    }
    // What each unit costs, or its minimum if that's more (a cost under its
    // minimum isn't allowed, and rises to it).
    let paid_for: BTreeMap<String, f64> =
        items.iter().filter(|i| i.kind == Kind::Unit).map(|i| (i.id.clone(), (i.cost.total() as f64).max(i.discount.min_matter + i.discount.min_energy).max(1.0))).collect();
    // How much more all of a unit's research adds together than each adds on
    // its own (draft 5): research on one unit compounds, and two that raise
    // the same defense more than compound. Each one's share of what they add
    // together is in proportion to what it adds alone, and never less than
    // that.
    let every: Vec<(&crate::data::Research, u32)> = f.buildings.iter().flat_map(|b| b.research.iter()).map(|r| (r, r.levels.max(1))).collect();
    let every_id: BTreeSet<&str> = every.iter().map(|(r, _)| r.id.as_str()).collect();
    let mut together: BTreeMap<&str, f64> = BTreeMap::new();
    for u in &f.units {
        let (bc, ba, br) = unit_raw(l, &tree, &u.id, &none, &[]);
        let (ac, aa, ar) = unit_raw(l, &tree, &u.id, &every_id, &every);
        let all = (ac + aa + ar) - (bc + ba + br);
        let mut alone = 0.0;
        for (r, levels) in &every {
            let (nc, na, nr) = unit_raw(l, &tree, &u.id, &[r.id.as_str()].into(), &[(*r, *levels)]);
            alone += ((nc + na + nr) - (bc + ba + br)).max(0.0);
        }
        together.insert(u.id.as_str(), if alone > 0.01 { finite(all / alone).max(1.0) } else { 1.0 });
    }
    for b in &f.buildings {
        for r in &b.research {
            let levels = r.levels.max(1);
            let mut raw = 0.0;
            let mut ab = 0.0;
            let mut touched = Vec::new();
            let researched: BTreeSet<&str> = [r.id.as_str()].into();
            // The most it adds to a unit for each resource the unit costs.
            let mut most_per_resource = 0.0f64;
            for u in &f.units {
                if tree.free(u) && !tree.form_of.iter().any(|(fid, _)| *fid == u.id) {
                    continue;
                }
                let (bc, ba, br) = unit_raw(l, &tree, &u.id, &none, &[]);
                let (nc, na, nr) = unit_raw(l, &tree, &u.id, &researched, &[(r, levels)]);
                let share = together.get(u.id.as_str()).copied().unwrap_or(1.0);
                let d = ((nc + na + nr) - (bc + ba + br)) * share;
                if d > 0.01 {
                    raw += d;
                    ab += (na - ba).max(0.0) * share;
                    touched.push(u.id.clone());
                    // (A form goes by the unit it's a form of.)
                    let of = tree.form_of.iter().find(|(fid, _)| *fid == u.id).map_or(u.id.as_str(), |(_, of)| *of);
                    let paid = paid_for.get(of).copied().unwrap_or(1.0);
                    most_per_resource = most_per_resource.max(d / paid);
                }
            }
            // Its minimums (draft 5): it pays off on every one of the units
            // it improves, so it costs at least what it adds to an army of
            // them, and takes as long as that many points would.
            let army = finite(l.discounts.research_army * most_per_resource * l.discounts.resource_per_point);
            let floors = Floors { resources: army, supply: 0.0, time: army * l.discounts.time_min_per_point, spread: true };
            let tri = (levels - 1) * levels / 2;
            let cost = Cost {
                matter: r.cost.matter.saturating_mul(levels).saturating_add(r.cost_per_level.matter.saturating_mul(tri)),
                energy: r.cost.energy.saturating_mul(levels).saturating_add(r.cost_per_level.energy.saturating_mul(tri)),
            };
            let depth = tree.building_depth(&b.id) + 1;
            let time = r.time * levels as f64;
            let mut flags = Vec::new();
            let discount = discounts(l, raw, ab, 1.0, cost, None, time, depth, &floors, &mut flags);
            if raw == 0.0 {
                flags.push(if tree.comes_from.values().any(|(_, res)| *res == Some(r.id.as_str())) { Flag::UnlocksUnit } else { Flag::ImprovesNothing });
            }
            let points = finite(raw * discount.mult);
            items.push(Item {
                kind: Kind::Research,
                id: r.id.clone(),
                name: r.name.clone(),
                combat: 0.0,
                abilities: ab,
                roles: 0.0,
                raw,
                depth,
                discount,
                cost,
                supply: None,
                time,
                points,
                starting: 0.0,
                flags,
                touched,
                levels,
            });
        }
    }
    let mut pts: Vec<f64> = items.iter().map(|i| i.points).collect();
    pts.sort_by(|a, b| b.total_cmp(a));
    let team_items: f64 = pts.iter().enumerate().map(|(i, p)| p * l.team_ratio.powi(i as i32)).sum();
    let in_play: f64 = f.units.iter().map(|u| u.start_count as f64 * tree.full_cost(&u.id).0.total() as f64).sum::<f64>()
        + f.buildings.iter().map(|b| b.start_count as f64 * b.cost.total() as f64).sum::<f64>();
    let team_start = l.start_per_resource * in_play;
    Report { items, team: team_items + team_start, team_items, team_start, start_gathers, start_rest }
}

/// A building's combat, roles and abilities, before discounts. `trains`:
/// whether it trains anything (its own, or kept through an upgrade).
fn building_parts(l: &Levers, rules: &Rules, b: &crate::data::Building, trains: bool) -> (f64, f64, f64) {
    let mut combat = 0.0;
    if !b.attacks.is_empty() {
        combat = combat_value(l, b.hp, &rules.building_defenses, l.building_speed, &b.attacks, false, 8.0, b.sight, b.health_regen) * l.scale;
    }
    let r = &l.roles;
    let mut roles = r.building_hp * b.hp + r.supply_per * b.supply_provided;
    if trains {
        roles += r.production_slot * b.production_slots as f64;
    }
    roles += r.dropoff_per_resource * b.dropoff.len() as f64;
    if b.on_node.is_some() {
        roles += r.on_node * b.collection_speed;
    }
    if b.attacks.is_empty() {
        roles += r.building_regen * b.health_regen;
    }
    let ab = if b.detection { l.ability.detection } else { 0.0 };
    // Kept to the coast or the water.
    let place = match b.placement {
        Placement::Land => 1.0,
        Placement::Coast => r.placement_coast,
        Placement::Water => r.placement_water,
    };
    (combat * place, roles * place, ab * place)
}

/// Raises every cost that's under its minimum to it (Henry, 2026-12-07: "the
/// costs should probably just snap to their minimums if they would go below
/// them"): matter, energy, supply and build time, for units and research, and
/// matter, energy and HP (its build time) for buildings. A paid transform's own
/// cost rises by what its whole cost lacks. Returns what rose, as "name: what
/// from → to".
pub fn snap_costs(l: &Levers, f: &mut Faction, rules: &Rules) -> Vec<String> {
    let before = f.clone();
    // Raising one unit can raise a transform's whole cost, never lower it; and
    // more HP makes a building stronger, which raises its minimum HP a little
    // (by less each time). So it takes a few rounds to settle.
    for _ in 0..64 {
        let r = report(l, f, rules);
        let mut any = false;
        for it in &r.items {
            for flag in &it.flags {
                let up = |have: f64, min: f64| -> f64 { (min - have).max(0.0) };
                match (it.kind, flag) {
                    (Kind::Unit | Kind::Building, Flag::Matter { have, min } | Flag::Energy { have, min }) => {
                        let matter = matches!(flag, Flag::Matter { .. });
                        let add = up(*have as f64, min.round()) as u32;
                        let cost = match it.kind {
                            Kind::Unit => f.units.iter_mut().find(|u| u.id == it.id).map(|u| &mut u.cost),
                            _ => f.buildings.iter_mut().find(|b| b.id == it.id).map(|b| &mut b.cost),
                        };
                        if let Some(c) = cost
                            && add > 0
                        {
                            let field = if matter { &mut c.matter } else { &mut c.energy };
                            *field = field.saturating_add(add);
                            any = true;
                        }
                    }
                    (Kind::Unit, Flag::Supply { have, min }) => {
                        let to = ((min - 1e-9) * 2.0).ceil() / 2.0;
                        if let Some(u) = f.units.iter_mut().find(|u| u.id == it.id)
                            && to > *have
                        {
                            u.supply = to;
                            any = true;
                        }
                    }
                    (Kind::Unit, Flag::Time { have, min }) => {
                        let add = ((up(*have, *min) - 1e-9) * 10.0).ceil() / 10.0;
                        if let Some(u) = f.units.iter_mut().find(|u| u.id == it.id)
                            && add > 0.0
                        {
                            let to = ((u.build_time + add) * 10.0).round() / 10.0;
                            u.build_time = to;
                            any = true;
                        }
                    }
                    (Kind::Research, Flag::Matter { have, min } | Flag::Energy { have, min }) => {
                        let matter = matches!(flag, Flag::Matter { .. });
                        let levels = it.levels.max(1);
                        let add = (up(*have as f64, min.round()) / levels as f64).ceil() as u32;
                        if let Some(res) = f.buildings.iter_mut().flat_map(|b| b.research.iter_mut()).find(|x| x.id == it.id)
                            && add > 0
                        {
                            let field = if matter { &mut res.cost.matter } else { &mut res.cost.energy };
                            *field = field.saturating_add(add);
                            any = true;
                        }
                    }
                    (Kind::Building, Flag::Hp { have, min }) => {
                        let to = (min - 1e-9).ceil();
                        if let Some(b) = f.buildings.iter_mut().find(|b| b.id == it.id)
                            && to > *have
                        {
                            b.hp = to;
                            any = true;
                        }
                    }
                    (Kind::Research, Flag::Time { min, .. }) => {
                        let levels = it.levels.max(1) as f64;
                        let to = ((min / levels - 1e-9) * 10.0).ceil() / 10.0;
                        if let Some(res) = f.buildings.iter_mut().flat_map(|b| b.research.iter_mut()).find(|x| x.id == it.id)
                            && to > res.time
                        {
                            res.time = to;
                            any = true;
                        }
                    }
                    _ => {}
                }
            }
        }
        if !any {
            break;
        }
    }
    // What rose, from before to after.
    let mut said = Vec::new();
    let mut rose = |name: &str, what: &str, a: String, b: String| {
        if a != b {
            said.push(format!("{name}: {what} {a} → {b}"));
        }
    };
    for (a, b) in before.units.iter().zip(&f.units) {
        rose(&b.name, "matter", a.cost.matter.to_string(), b.cost.matter.to_string());
        rose(&b.name, "energy", a.cost.energy.to_string(), b.cost.energy.to_string());
        rose(&b.name, "supply", a.supply.to_string(), b.supply.to_string());
        rose(&b.name, "build time", format!("{}s", a.build_time), format!("{}s", b.build_time));
    }
    for (a, b) in before.buildings.iter().zip(&f.buildings) {
        rose(&b.name, "matter", a.cost.matter.to_string(), b.cost.matter.to_string());
        rose(&b.name, "energy", a.cost.energy.to_string(), b.cost.energy.to_string());
        rose(&b.name, "HP", a.hp.to_string(), b.hp.to_string());
        for (ra, rb) in a.research.iter().zip(&b.research) {
            rose(&rb.name, "matter", ra.cost.matter.to_string(), rb.cost.matter.to_string());
            rose(&rb.name, "energy", ra.cost.energy.to_string(), rb.cost.energy.to_string());
            rose(&rb.name, "time", format!("{}s", ra.time), format!("{}s", rb.time));
        }
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::RULES_TOML;
    use crate::test_factions::{TERRAN_TOML, ZERG_TOML};

    fn priced(text: &str) -> Report {
        report(&Levers::standard(), &Faction::parse(text).unwrap(), &Rules::parse(RULES_TOML).unwrap())
    }

    /// (23.4 after discounts until 2026-12-20, when the lowest price came down by a fifth:
    /// its 50 matter is a quarter over the lowest now, which costs it a fifth of its points.)
    #[test]
    fn a_marine_is_worth_50_raw_and_19_after_discounts() {
        let r = priced(TERRAN_TOML);
        let m = r.item(Kind::Unit, "marine").unwrap();
        assert!((m.combat - 50.0).abs() < 0.5, "the scale lever is out of date: a Marine's combat is {}", m.combat);
        assert!((m.points - 18.65).abs() < 0.3, "{}", m.points);
        assert_eq!(m.depth, 1);
    }

    #[test]
    fn the_team_costs_match_the_draft() {
        // The numbers in design/points/draft4-tables.md, from the first (Python)
        // calculator.
        let t = priced(TERRAN_TOML);
        let z = priced(ZERG_TOML);
        // The items' part was 367 and 315 in the first draft; gathering speed,
        // spells' numbers and so on (2026-12-07) moved it a little, each unit's circle
        // coming from its sprite (2026-12-11) a little more, and what's in play at the
        // start adds 60 to each. Draft 5 (2026-12-12) measures a worker's trip over
        // 5 tiles, and a research that costs less than its new minimum is no longer
        // discounted for costing more than its points. It also counts uneven
        // defenses for more than their average (the geometric mean of the three),
        // and prices a unit's research together: Zerg's carapace and the
        // Ultralisk's plating reach defenses of 80 between them, which is most
        // of Zerg's 51 more. And it counts range past 9 tiles: the sieged Siege
        // Tank's 12 is most of Terran's 33 more. Standing still counts as a speed
        // of 0.5, not 1.5 (2026-12-19): the sieged form is no longer the Siege
        // Tank's better one, which is Terran's 45 fewer, and the burrowed Lurker
        // fights for less, Zerg's 5 fewer. The lowest price came down by a fifth
        // (2026-12-20), and what costs more than it now counts for less: Terran's
        // 346 is 288, and Zerg's 361 is 342 (more of Zerg's prices were under their
        // old lowest, which isn't discounted).
        assert!((t.team_items - 288.2).abs() < 1.0, "Terran {}", t.team_items);
        assert!((z.team_items - 341.7).abs() < 1.0, "Zerg {}", z.team_items);
        assert!((t.team_start - 60.0).abs() < 1e-9 && (z.team_start - 60.0).abs() < 1e-9);
        assert_eq!(t.team, t.team_items + t.team_start);
        let lurker = z.item(Kind::Unit, "lurker").unwrap();
        assert_eq!(lurker.depth, 4);
        assert_eq!(lurker.cost, Cost { matter: 185, energy: 65 });
        let tank = t.item(Kind::Unit, "siege_tank").unwrap();
        // (61 with the lowest price a fifth lower, 2026-12-20; 77 with standing still
        // counted as 0.5, 2026-12-19; 162 at 1.5, with its sieged form's 12 tiles of
        // range counted, draft 5; 107 counted as 9.)
        assert!((tank.points - 61.3).abs() < 1.0, "{}", tank.points);
        let plating = t.item(Kind::Research, "ship_plating").unwrap();
        // (265 with the plating's and the Battlecruiser's other research counted
        // together, draft 5; 240 on its own.)
        assert!((plating.raw - 265.0).abs() < 1.0, "{}", plating.raw);
    }

    #[test]
    fn costs_snap_up_to_their_minimums_and_no_further() {
        let l = Levers::standard();
        let rules = Rules::parse(RULES_TOML).unwrap();
        for text in [TERRAN_TOML, ZERG_TOML] {
            let mut f = Faction::parse(text).unwrap();
            let said = snap_costs(&l, &mut f, &rules);
            assert!(!said.is_empty());
            let r = report(&l, &f, &rules);
            for it in &r.items {
                let left: Vec<&Flag> = it.flags.iter().filter(|x| matches!(x, Flag::Matter { .. } | Flag::Energy { .. } | Flag::Supply { .. } | Flag::Time { .. } | Flag::Hp { .. })).collect();
                assert!(left.is_empty(), "{}: {left:?}", it.id);
            }
            // Snapped is snapped: nothing more to do.
            assert!(snap_costs(&l, &mut f, &rules).is_empty());
        }
        // The Marine and the Siege Tank are at their minimums already (the tank
        // rose while standing still counted as 1.5), and a Lurker's own cost
        // rises only by what its whole cost (with the Hydralisk) lacks.
        let mut z = Faction::parse(ZERG_TOML).unwrap();
        let said = snap_costs(&l, &mut z, &rules);
        // The Sunken Colony's build time was under its minimum: it gets more HP,
        // said once, from where it was to where it settled.
        let sunken: Vec<&String> = said.iter().filter(|s| s.starts_with("Sunken Colony: HP")).collect();
        assert_eq!(sunken.len(), 1, "{said:?}");
        assert!(z.building("sunken_colony").unwrap().hp > 300.0);
        let mut t = Faction::parse(TERRAN_TOML).unwrap();
        snap_costs(&l, &mut t, &rules);
        assert_eq!(t.unit("marine").unwrap().cost.matter, 50);
        assert_eq!(t.unit("siege_tank").unwrap().cost.matter, 185);
        assert_eq!(t.unit("siege_tank").unwrap().supply, 2.0);
    }

    /// Henry, 2026-12-09: "It looks like you can just make the starting
    /// worker arbitrarily expensive and gather arbitrarily quickly." In socket
    /// mode each copy in play at the start counts a tenth of its raw points,
    /// whatever its price; and nothing that starts in play fights much.
    #[test]
    fn what_starts_in_play_counts_and_doesnt_fight_much() {
        let l = Levers::standard();
        let rules = Rules::parse(RULES_TOML).unwrap();
        let t = Faction::parse(TERRAN_TOML).unwrap();
        let rep = report(&l, &t, &rules);
        let scv = rep.item(Kind::Unit, "scv").unwrap();
        assert!((scv.starting - 4.0 * l.start_share * scv.raw).abs() < 1e-6, "{}", scv.starting);
        assert!((scv.socket_points() - scv.points - scv.starting).abs() < 1e-9);
        assert_eq!(rep.item(Kind::Unit, "marine").unwrap().starting, 0.0);
        let cc = rep.item(Kind::Building, "command_center").unwrap();
        assert!((cc.starting - l.start_share * cc.raw).abs() < 1e-6);
        // The real SCV may start in play, at 16 combat points.
        assert!(scv.combat.round() <= l.start_combat_most, "{}", scv.combat);
        assert!(!scv.flags.iter().any(|f| matches!(f, Flag::FightsAtStart { .. })));
        // A price that's sky-high shrinks its own points, not its starting copies'.
        let mut dear = t.clone();
        dear.units.iter_mut().find(|u| u.id == "scv").unwrap().cost.matter = 5000;
        let rep2 = report(&l, &dear, &rules);
        let dear_scv = rep2.item(Kind::Unit, "scv").unwrap();
        assert!(dear_scv.points < scv.points / 3.0 && (dear_scv.starting - scv.starting).abs() < 1e-6);
        // An SCV with a Marine's gun is a fighter, which can't start in play.
        let mut armed = t.clone();
        let marine_attacks = t.unit("marine").unwrap().attacks.clone();
        armed.units.iter_mut().find(|u| u.id == "scv").unwrap().attacks = marine_attacks;
        let rep3 = report(&l, &armed, &rules);
        assert!(rep3.item(Kind::Unit, "scv").unwrap().flags.iter().any(|f| matches!(f, Flag::FightsAtStart { .. })));
        // A Marine that doesn't start in play is fine.
        assert!(!rep3.item(Kind::Unit, "marine").unwrap().breaks_rules());
    }

    #[test]
    fn what_a_player_sets_counts() {
        let l = Levers::standard();
        let rules = Rules::parse(RULES_TOML).unwrap();
        let price = |f: &Faction, id: &str| report(&l, f, &rules).items.iter().find(|i| i.id == id).unwrap().raw;
        let base = Faction::parse(TERRAN_TOML).unwrap();
        // A heal that heals twice as much a mana.
        let mut f = base.clone();
        for a in &mut f.units.iter_mut().find(|u| u.id == "medic").unwrap().abilities {
            if let Ability::Heal { health_per_mana, .. } = a {
                *health_per_mana *= 2.0;
            }
        }
        assert!(price(&f, "medic") > price(&base, "medic") + 20.0);
        // Faster gathering.
        let mut f = base.clone();
        for a in &mut f.units.iter_mut().find(|u| u.id == "scv").unwrap().abilities {
            if let Ability::Gather { amount: Some(am), .. } = a {
                *am *= 2.0;
            }
        }
        assert!(price(&f, "scv") > price(&base, "scv") + 10.0);
        // More mana, a bigger yamato.
        let mut f = base.clone();
        f.units.iter_mut().find(|u| u.id == "battlecruiser").unwrap().mana.as_mut().unwrap().regen *= 2.0;
        assert!(price(&f, "battlecruiser") > price(&base, "battlecruiser"));
        // Climbing.
        let mut f = base.clone();
        f.units.iter_mut().find(|u| u.id == "marine").unwrap().movement.push(Movement::Climb);
        assert!(price(&f, "marine") > price(&base, "marine"));
        // Starting with more workers costs team points.
        let mut f = base.clone();
        f.units.iter_mut().find(|u| u.id == "scv").unwrap().start_count += 2;
        let (a, b) = (report(&l, &base, &rules), report(&l, &f, &rules));
        assert!((b.team - a.team - 2.0 * 50.0 * l.start_per_resource).abs() < 1e-6);
        // The reference versions get exactly the points the lab measured.
        let medic = report(&l, &base, &rules).items.into_iter().find(|i| i.id == "medic").unwrap();
        assert!((medic.abilities - l.ability.heal).abs() < 1e-6, "{}", medic.abilities);
    }

    /// Draft 5: a gatherer costs, takes as long to make and takes as much
    /// supply as its gathering is worth, by the minimal kit's worker. (Under
    /// draft 4 a worker that gathered only matter cost 37 and took 3.7 s,
    /// and its team beat teams with half as many points again.)
    #[test]
    fn a_gatherer_is_no_cheaper_than_the_kits_worker_for_its_speed() {
        let l = Levers::standard();
        let rules = Rules::parse(RULES_TOML).unwrap();
        let cost_flags = |it: &Item| it.flags.iter().filter(|x| matches!(x, Flag::Matter { .. } | Flag::Energy { .. } | Flag::Supply { .. } | Flag::Time { .. })).count();
        // The kit's own worker is exactly at its minimums.
        let kit = crate::edit::minimal_kit();
        let rep = report(&l, &kit, &rules);
        let w = rep.item(Kind::Unit, "worker").unwrap();
        assert_eq!(cost_flags(w), 0, "{:?}", w.flags);
        assert!((w.discount.min_matter - 60.0).abs() < 1e-6 && (w.discount.min_time - 12.0).abs() < 1e-6 && w.discount.min_supply == Some(1.0), "{:?}", w.discount);
        assert!((w.discount.mult - 1.0).abs() < 1e-9, "at its minimums it's not discounted: {:?}", w.discount);
        // A cheaper, quicker, smaller one isn't allowed, and rises to them.
        let mut cheap = kit.clone();
        {
            let u = cheap.units.iter_mut().find(|u| u.id == "worker").unwrap();
            (u.cost.matter, u.build_time, u.supply) = (37, 3.7, 0.5);
        }
        assert_eq!(cost_flags(report(&l, &cheap, &rules).item(Kind::Unit, "worker").unwrap()), 3);
        snap_costs(&l, &mut cheap, &rules);
        let u = cheap.unit("worker").unwrap();
        assert_eq!((u.cost.matter, u.build_time, u.supply), (60, 12.0, 1.0));
        // One that carries twice as much a trip is worth two of them.
        let mut fast = kit.clone();
        for a in &mut fast.units.iter_mut().find(|u| u.id == "worker").unwrap().abilities {
            if let Ability::Gather { amount: Some(am), .. } = a {
                *am *= 2.0;
            }
        }
        snap_costs(&l, &mut fast, &rules);
        let u = fast.unit("worker").unwrap();
        assert_eq!((u.cost.matter, u.build_time, u.supply), (120, 24.0, 2.0));
        // One a tenth quicker costs a tenth more, and no more supply.
        let mut quick = kit.clone();
        for a in &mut quick.units.iter_mut().find(|u| u.id == "worker").unwrap().abilities {
            if let Ability::Gather { amount: Some(am), .. } = a {
                *am *= 1.1;
            }
        }
        snap_costs(&l, &mut quick, &rules);
        let u = quick.unit("worker").unwrap();
        assert_eq!((u.cost.matter, u.supply), (66, 1.0));
    }

    /// Draft 5: a research pays off on every one of the units it improves,
    /// so it costs at least what it adds to an army of them. (Under draft 4
    /// one that doubled a 29-matter unit's damage cost 14 matter.)
    #[test]
    fn a_research_costs_what_it_adds_to_an_army() {
        let l = Levers::standard();
        let rules = Rules::parse(RULES_TOML).unwrap();
        let mut f = crate::edit::minimal_kit();
        let soldier = crate::edit::new_unit(&mut f);
        let hall = f.buildings[0].id.clone();
        let rid = crate::edit::new_research(&mut f, &hall).unwrap();
        {
            let damage = f.unit(&soldier).unwrap().attacks[0].damage;
            let r = f.buildings.iter_mut().flat_map(|b| b.research.iter_mut()).find(|r| r.id == rid).unwrap();
            r.effects = vec![crate::data::ResearchEffect { units: vec![soldier.clone()], stat: Stat::Damage, add: damage }];
            (r.cost, r.time, r.levels) = (Cost { matter: 1, energy: 0 }, 3.0, 1);
        }
        snap_costs(&l, &mut f, &rules);
        let rep = report(&l, &f, &rules);
        let (unit, res) = (rep.item(Kind::Unit, &soldier).unwrap(), rep.item(Kind::Research, &rid).unwrap());
        // What it adds to 2000 resources' worth of the unit, at the lowest price for a
        // point.
        let paid = unit.cost.total() as f64;
        let want = l.discounts.research_army * res.raw / paid * l.discounts.resource_per_point;
        assert!(res.raw > 1.0 && want > 10.0 * res.raw, "{} {}", res.raw, want);
        assert!((res.cost.total() as f64 - want).abs() <= 1.0, "{:?} {}", res.cost, want);
        assert!((res.time - want * l.discounts.time_min_per_point).abs() <= 0.1, "{} {}", res.time, want);
        assert!(!res.breaks_rules(), "{:?}", res.flags);
        // At its minimum it isn't discounted for its cost, but for rounding its cost to a
        // whole resource.
        assert!((res.discount.parts[0] - 1.0).abs() < 1.0 / res.cost.total() as f64, "{:?}", res.discount.parts);
        // A dearer unit's research is cheaper for the same gain: there are
        // fewer of the unit in an army.
        let mut dear = f.clone();
        dear.units.iter_mut().find(|u| u.id == soldier).unwrap().cost.matter *= 2;
        let again = report(&l, &dear, &rules);
        let d = &again.item(Kind::Research, &rid).unwrap().discount;
        assert!((d.min_matter + d.min_energy - want / 2.0).abs() <= 1.0, "{d:?}");
    }

    /// Draft 5: toughness is the geometric mean of what the three defenses
    /// are each worth. (By the average of its defenses, draft 4's count, a
    /// unit that melee and ranged attacks couldn't hurt counted as three
    /// times as tough, and won 18 matches of 18 against teams with little
    /// that's special. By the plain average of the three, the first fix, a
    /// hole in the defenses earned nothing. Henry, 2026-12-12: "I want to
    /// reward uneven defenses at least a little bit. I think we need some
    /// kind of middle ground because 0/50/25 should definitely cost less
    /// than 30/30/30".)
    #[test]
    fn uneven_defenses_count_between_their_average_and_one_at_a_time() {
        let l = Levers::standard();
        let t = |m: f64, r: f64, s: f64| toughness(&l, &Defenses { melee: m, ranged: r, special: s });
        // Alike, they count as they always did.
        assert!((t(30.0, 30.0, 30.0) - 1.0 / 0.7).abs() < 1e-9);
        // Henry's case: a building's defenses cost less than 30 all round.
        assert!(t(0.0, 50.0, 25.0) < t(30.0, 30.0, 30.0) * 0.98);
        // Uneven defenses count for more than their average (draft 4's
        // count), and for less than the three taken one at a time.
        let by_average = |m: f64, r: f64, s: f64| 1.0 / (1.0 - (m + r + s) / 300.0);
        let one = |v: f64| 1.0 / (1.0 - v / 100.0);
        let one_at_a_time = |m: f64, r: f64, s: f64| (one(m) + one(r) + one(s)) / 3.0;
        for (m, r, s) in [(0.0, 50.0, 25.0), (45.0, 45.0, 0.0), (90.0, 90.0, 0.0), (90.0, 0.0, 0.0)] {
            assert!(t(m, r, s) > by_average(m, r, s) && t(m, r, s) < one_at_a_time(m, r, s), "{m} {r} {s}");
        }
        // At the most a defense can be, two of three count 4.6 times: 2.5 by
        // their average, 7 one at a time.
        let most = crate::data::MOST_DEFENSE;
        assert!((t(most, most, 0.0) - 100f64.cbrt()).abs() < 1e-9);
        // The lever's two ends are the two counts it lies between.
        let at = |p: f64| toughness(&Levers { toughness_mean: p, ..l.clone() }, &Defenses { melee: most, ranged: most, special: 0.0 });
        assert!((at(-1.0) - 2.5).abs() < 1e-9 && (at(1.0) - 7.0).abs() < 1e-9);
        // And nothing counts as out of reach: past the most, it's the most.
        assert_eq!(t(100.0, 100.0, 100.0), t(most, most, most));
    }

    /// Draft 5: range counts all the way to the furthest an attack can reach.
    /// (It stopped at 9 tiles, so reach past 9 was free, and a team of
    /// 20-tile archers beat Legion and Raiders 12 times of 12.)
    #[test]
    fn range_counts_as_far_as_an_attack_can_reach() {
        let l = Levers::standard();
        let shot = |range: f64| Attack { range, ..Faction::parse(TERRAN_TOML).unwrap().unit("marine").unwrap().attacks[0].clone() };
        let none = Defenses { melee: 0.0, ranged: 0.0, special: 0.0 };
        let value = |range: f64| attack_value(&l, 40.0, &none, 3.0, &shot(range), false, 8.0, 7.0, 0.0);
        let most = crate::data::MOST_RANGE;
        assert!(value(most) > value(10.0) && value(10.0) > value(9.0));
        assert_eq!(l.range_cap, most);
        // And research takes it no further.
        let f = Faction::parse(TERRAN_TOML).unwrap();
        let marine = f.unit("marine").unwrap().clone();
        let far = crate::data::Research { effects: vec![crate::data::ResearchEffect { units: vec!["marine".into()], stat: Stat::Range, add: 50.0 }], ..f.buildings.iter().flat_map(|b| b.research.iter()).next().unwrap().clone() };
        assert_eq!(apply_research(&marine, &far, 1).attacks[0].range, most);
    }

    /// Henry, 2026-12-19: "It makes sense for slowing to a crawl to give you
    /// points back though. The problem is really just that 0 should get you
    /// more points", and "we should just have diminishing returns below about
    /// 1". Above 1 a unit's speed counts as it is; under 1 every bit slower
    /// costs less, less and less so, and standing still least of all.
    #[test]
    fn slower_is_cheaper_with_diminishing_returns_below_1_and_standing_still_cheapest() {
        let l = Levers::standard();
        let marine = Faction::parse(TERRAN_TOML).unwrap().unit("marine").unwrap().attacks[0].clone();
        let none = Defenses { melee: 0.0, ranged: 0.0, special: 0.0 };
        let value = |speed: f64| attack_value(&l, 40.0, &none, speed, &marine, false, 8.0, 7.0, 0.0);
        let speeds = [0.0, crate::data::MIN_SPEED, 0.5, 0.75, 1.0, 1.5, 3.0];
        for w in speeds.windows(2) {
            assert!(value(w[0]) < value(w[1]), "{} costs less than {}", w[0], w[1]);
        }
        for v in [1.0, 1.5, 3.0] {
            assert_eq!(counted_speed(&l, v), v);
        }
        assert_eq!(counted_speed(&l, 0.0), l.still_speed);
        // It meets the speed at 1 without a corner, and each step down gives
        // back less than the one above it.
        let step = 1e-6;
        assert!((counted_speed(&l, 1.0 - step) - (1.0 - step)).abs() < 1e-9);
        let back = |a: f64, b: f64| counted_speed(&l, b) - counted_speed(&l, a);
        assert!(back(0.0, 0.25) < back(0.25, 0.5) && back(0.25, 0.5) < back(0.5, 0.75) && back(0.5, 0.75) < back(0.75, 1.0));
        // A building's attack still counts the lab's 1.5.
        assert_eq!(counted_speed(&l, l.building_speed), 1.5);
    }

    /// Draft 5: a unit's research is priced together. (Four researches that
    /// each added 25 to every defense cost 629 matter apiece, priced one at
    /// a time, and between them made an army nothing could hurt.)
    #[test]
    fn research_on_one_unit_is_priced_together() {
        let l = Levers::standard();
        let rules = Rules::parse(RULES_TOML).unwrap();
        let mut f = crate::edit::minimal_kit();
        let soldier = crate::edit::new_unit(&mut f);
        let hall = f.buildings[0].id.clone();
        let plate = |f: &mut Faction| {
            let rid = crate::edit::new_research(f, &hall).unwrap();
            let r = f.buildings.iter_mut().flat_map(|b| b.research.iter_mut()).find(|r| r.id == rid).unwrap();
            r.effects = vec![crate::data::ResearchEffect { units: vec![soldier.clone()], stat: Stat::Defense, add: 30.0 }];
            (r.cost, r.time, r.levels) = (Cost { matter: 1, energy: 0 }, 3.0, 1);
            rid
        };
        let first = plate(&mut f);
        let alone = report(&l, &f, &rules).item(Kind::Research, &first).unwrap().raw;
        let second = plate(&mut f);
        let third = plate(&mut f);
        let rep = report(&l, &f, &rules);
        let each: Vec<f64> = [&first, &second, &third].iter().map(|id| rep.item(Kind::Research, id).unwrap().raw).collect();
        // Alike, so they share alike; and each is worth more beside the others
        // than alone, since defenses of 90 are far more than three times 30.
        assert!((each[0] - each[1]).abs() < 1e-6 && (each[1] - each[2]).abs() < 1e-6, "{each:?}");
        assert!(each[0] > 2.0 * alone, "{} {alone}", each[0]);
        // Between them they're what all three add to the unit.
        let (bc, ba, br) = unit_raw(&l, &Tree::new(&f), &soldier, &BTreeSet::new(), &[]);
        let all: Vec<(&crate::data::Research, u32)> = f.buildings.iter().flat_map(|b| b.research.iter()).map(|r| (r, 1)).collect();
        let (ac, aa, ar) = unit_raw(&l, &Tree::new(&f), &soldier, &all.iter().map(|(r, _)| r.id.as_str()).collect(), &all);
        let together = (ac + aa + ar) - (bc + ba + br);
        assert!((each.iter().sum::<f64>() - together).abs() < 1e-6, "{each:?} {together}");
        // Research that doesn't compound is priced as it was: one on its own
        // is its own share.
        assert!(alone > 0.0);
    }

    /// Draft 5: a free design starts with no more than the minimal kit
    /// does. (One more worker at the start won 23 matches of 24.)
    #[test]
    fn a_free_design_starts_with_no_more_than_the_kit() {
        let l = Levers::standard();
        let rules = Rules::parse(RULES_TOML).unwrap();
        let start_flags = |f: &Faction| -> Vec<String> { report(&l, f, &rules).items.iter().flat_map(|i| i.flags.clone()).filter(|x| matches!(x, Flag::StartGathers { .. } | Flag::StartTooBig { .. })).map(|x| x.to_string()).collect() };
        let kit = crate::edit::minimal_kit();
        let rep = report(&l, &kit, &rules);
        // (The rest was 120 until the lowest price came down by a fifth, 2026-12-20.)
        assert!((rep.start_gathers - 4.0).abs() < 1e-9 && (rep.start_rest - 96.0).abs() < 1.0, "{} {}", rep.start_gathers, rep.start_rest);
        assert!(start_flags(&kit).is_empty());
        // A fifth worker.
        let mut five = kit.clone();
        five.units.iter_mut().find(|u| u.id == "worker").unwrap().start_count = 5;
        let said = start_flags(&five);
        assert!(said.len() == 1 && said[0].contains("5.0 plain workers"), "{said:?}");
        // Two workers that each gather like two are four.
        let mut two = kit.clone();
        {
            let u = two.units.iter_mut().find(|u| u.id == "worker").unwrap();
            u.start_count = 2;
            for a in &mut u.abilities {
                if let Ability::Gather { amount: Some(am), .. } = a {
                    *am *= 2.0;
                }
            }
        }
        assert!(start_flags(&two).is_empty());
        two.units.iter_mut().find(|u| u.id == "worker").unwrap().start_count = 3;
        assert_eq!(start_flags(&two).len(), 1);
        // A second building in play, that gives supply.
        let mut built = kit.clone();
        let b = crate::edit::new_building(&mut built);
        {
            let x = built.buildings.iter_mut().find(|x| x.id == b).unwrap();
            (x.start_count, x.supply_provided) = (1, 8.0);
        }
        assert!(start_flags(&built).iter().any(|s| s.contains("besides gatherers")), "{:?}", start_flags(&built));
        // A template fixes its own start.
        let mut socketed = five.clone();
        socketed.faction.template = Some("One gate".into());
        assert!(start_flags(&socketed).is_empty());
    }

    #[test]
    fn silly_stats_give_finite_points() {
        let mut f = Faction::parse(TERRAN_TOML).unwrap();
        let m = f.units.iter_mut().find(|u| u.id == "marine").unwrap();
        m.attacks[0].cooldown = 0.0;
        m.attacks[0].damage = 0.0;
        m.health = 0.0;
        m.speed = 0.0;
        let r = report(&Levers::standard(), &f, &Rules::parse(RULES_TOML).unwrap());
        assert!(r.team.is_finite());
        assert!(r.items.iter().all(|i| i.points.is_finite()));
    }
}
