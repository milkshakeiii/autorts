//! Combat: health and mana, attacks and defenses, area attacks and on-hit effects,
//! orders, sight and fog of war, and death. Abilities are in `abilities.rs`.
//!
//! Health and mana are kept in thousandths ("milli"), like resources, so everything
//! stays whole-number arithmetic and repeats exactly. Defenses are kept in tenths of
//! a percent. Distances are sub-pixels, and attack ranges are measured edge to edge,
//! as in Brood War.

use crate::data::{Ability, AreaShape, AttackType, BuffOn, Defenses, Effect, Faction, LockdownCondition, Rules, Stat, Targets};
use crate::game::{Game, dist_to_rect};
use crate::combat_events::CombatEvent;
use crate::terrain::{Pos, TILE};
use crate::world::TICKS_PER_SECOND;

pub(crate) const MILLI: i64 = 1000;
/// How often fog of war is worked out again, in ticks.
const VISION_EVERY: u64 = 4;
/// How often an idle or attack-moving unit looks for a target, in ticks.
const LOOK_EVERY: u64 = 6;
/// How often a chasing unit re-aims its move at a moving target, in ticks.
const CHASE_EVERY: u64 = 12;
/// Invisibility that lasts until the unit attacks.
pub const UNTIL_ATTACK: u32 = u32::MAX;
/// How long a unit chases a target without firing before it looks for another, in ticks.
const GIVE_UP: u64 = 24;
/// How much further off than right up against a building (`UnitKind::against`) a big unit
/// can still strike it from: where it stops, and pushed about a little.
const AGAINST: i64 = TILE as i64 / 4;
/// Spatial grid cell size for finding targets, in tiles.
const GRID_TILES: i32 = 4;
/// How often auras reach out again, and so how long one stays on a unit that has left it,
/// in ticks.
const AURA_EVERY: u64 = 6;

pub(crate) fn ticks(seconds: f64) -> u32 {
    (seconds * TICKS_PER_SECOND as f64).round().max(1.0) as u32
}
pub(crate) fn milli(v: f64) -> i64 {
    (v * MILLI as f64).round() as i64
}
/// Tiles to sub-pixels.
pub(crate) fn tiles(v: f64) -> i64 {
    (v * TILE as f64).round() as i64
}
/// Per second to thousandths per tick.
pub(crate) fn per_tick(v: f64) -> i64 {
    (v * MILLI as f64 / TICKS_PER_SECOND as f64).round() as i64
}
fn permille(d: &Defenses) -> [i64; 3] {
    [(d.melee * 10.0).round() as i64, (d.ranged * 10.0).round() as i64, (d.special * 10.0).round() as i64]
}
fn type_index(t: AttackType) -> usize {
    match t {
        AttackType::Melee => 0,
        AttackType::Ranged => 1,
        AttackType::Special => 2,
    }
}

#[derive(Clone, Debug)]
pub struct AttackRules {
    pub kind: AttackType,
    /// Thousandths of a hit point.
    pub damage: i64,
    pub cooldown: u32,
    /// Sub-pixels, edge to edge.
    pub range: i64,
    pub min_range: i64,
    pub targets: Targets,
    /// Shape, radius and full-damage radius (sub-pixels).
    pub area: Option<(AreaShape, i64, i64)>,
    pub effects: Vec<EffectRules>,
    /// Its animation, from the unit's art: when its hit lands or its shot leaves, and
    /// what it throws (`art`). Tower attacks use the same timing as units.
    pub swing: Option<crate::art::Swing>,
}

impl AttackRules {
    fn from_data(a: &crate::data::Attack) -> AttackRules {
        AttackRules {
            kind: a.kind,
            damage: milli(a.damage),
            cooldown: ticks(a.cooldown),
            range: tiles(a.range),
            min_range: tiles(a.min_range),
            targets: a.targets,
            area: a.area.map(|ar| (ar.shape, tiles(ar.radius), tiles(ar.full_radius.unwrap_or(ar.radius)))),
            effects: a.effects.iter().map(EffectRules::from_data).collect(),
            swing: None,
        }
    }

    pub fn hits(&self, flies: bool) -> bool {
        match self.targets {
            Targets::Ground => !flies,
            Targets::Air => flies,
            Targets::Both => true,
        }
    }
}

#[derive(Clone, Debug)]
pub enum EffectRules {
    Poison { per_tick: i64, ticks: u32, can_kill: bool },
    Slow { move_percent: i64, attack_percent: i64, ticks: u32 },
    Weaken { defense_permille: i64, attack_percent: i64, ticks: u32, max_stacks: u32 },
    Lifelink { permille: i64 },
}

impl EffectRules {
    fn from_data(e: &Effect) -> EffectRules {
        match *e {
            Effect::Poison { damage, duration } => {
                let t = ticks(duration);
                EffectRules::Poison { per_tick: milli(damage) / t as i64, ticks: t, can_kill: true }
            }
            Effect::Slow { move_percent, attack_percent, duration } => {
                EffectRules::Slow { move_percent: move_percent.round() as i64, attack_percent: attack_percent.round() as i64, ticks: ticks(duration) }
            }
            Effect::Weaken { defense_percent, attack_percent, duration, max_stacks } => EffectRules::Weaken {
                defense_permille: (defense_percent * 10.0).round() as i64,
                attack_percent: attack_percent.round() as i64,
                ticks: ticks(duration),
                max_stacks,
            },
            Effect::Lifelink { percent } => EffectRules::Lifelink { permille: (percent * 10.0).round() as i64 },
        }
    }
}

/// What buffs raise on a unit (`data::Raises`), in the simulation's units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Raised {
    pub damage_percent: i64,
    pub attack_percent: i64,
    pub move_percent: i64,
    pub range: i64,
    pub defenses: [i64; 3],
    /// Thousandths per tick.
    pub regen: i64,
}

impl Raised {
    fn from_data(r: &crate::data::Raises) -> Raised {
        Raised {
            damage_percent: r.damage_percent.round() as i64,
            attack_percent: r.attack_speed_percent.round() as i64,
            move_percent: r.move_speed_percent.round() as i64,
            range: tiles(r.attack_range),
            defenses: permille(&Defenses { melee: r.melee_defense, ranged: r.ranged_defense, special: r.special_defense }),
            regen: per_tick(r.health_regen),
        }
    }

    /// The most of each: buffs of the same number don't add up.
    fn most(self, o: &Raised) -> Raised {
        Raised {
            damage_percent: self.damage_percent.max(o.damage_percent),
            attack_percent: self.attack_percent.max(o.attack_percent),
            move_percent: self.move_percent.max(o.move_percent),
            range: self.range.max(o.range),
            defenses: std::array::from_fn(|i| self.defenses[i].max(o.defenses[i])),
            regen: self.regen.max(o.regen),
        }
    }
}

/// A buff on a unit: whose ability it is (its kind and which of the kind's), and how many
/// ticks are left. The same ability cast again starts its time over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buffed {
    pub kind: usize,
    pub ability: usize,
    pub ticks: u32,
}

/// An ability, with its numbers in the simulation's units.
#[derive(Clone, Debug)]
pub enum AbilityRules {
    Detection,
    /// Invisible for some ticks, or (`None`) until the unit attacks.
    Invisibility { mana: i64, ticks: Option<u32> },
    Stim { health: i64, mana: i64, attack_percent: i64, move_percent: i64, ticks: u32 },
    /// Heals `amount` (thousandths) each use, up to once every cooldown.
    Heal { amount: i64, health_per_mana: i64, range: i64 },
    Lockdown { mana: i64, range: i64, ticks: u32, condition: LockdownCondition },
    Matrix { mana: i64, range: i64, absorbs: i64, ticks: u32 },
    Emp { mana: i64, range: i64, radius: i64 },
    PoisonCloud { mana: i64, range: i64, radius: i64, per_tick: i64, ticks: u32, can_kill: bool },
    SlowCloud { mana: i64, range: i64, radius: i64, move_percent: i64, attack_percent: i64, ticks: u32 },
    SpellAttack { mana: i64, range: i64, damage: i64, kind: AttackType },
    /// Takes `permille` of the target's maximum health, as special damage.
    Deathtouch { mana: i64, range: i64, permille: i64, targets: Targets, summons: Option<(usize, u32)> },
    /// Each attack costs this while the unit can pay, for that much more damage and these
    /// effects.
    EnhancedAttack { mana: i64, health: i64, damage_percent: i64, effects: Vec<EffectRules> },
    Blink { mana: i64, range: i64 },
    /// Takes up to `amount` mana, for `per_mana` thousandths of damage each.
    ManaBurn { mana: i64, range: i64, amount: i64, per_mana: i64 },
    Buff { mana: i64, on: BuffOn, range: i64, radius: i64, raises: Raised, ticks: u32 },
    Transform { into: Vec<usize> },
    /// Building, repairing and gathering, which the economy handles.
    Worker,
}

impl AbilityRules {
    pub fn mana(&self) -> i64 {
        match *self {
            AbilityRules::Invisibility { mana, .. }
            | AbilityRules::Stim { mana, .. }
            | AbilityRules::Lockdown { mana, .. }
            | AbilityRules::Matrix { mana, .. }
            | AbilityRules::Emp { mana, .. }
            | AbilityRules::PoisonCloud { mana, .. }
            | AbilityRules::SlowCloud { mana, .. }
            | AbilityRules::SpellAttack { mana, .. }
            | AbilityRules::Blink { mana, .. }
            | AbilityRules::ManaBurn { mana, .. }
            | AbilityRules::Buff { mana, .. }
            | AbilityRules::Deathtouch { mana, .. } => mana,
            _ => 0,
        }
    }

    pub fn range(&self) -> Option<i64> {
        match *self {
            AbilityRules::Lockdown { range, .. }
            | AbilityRules::Matrix { range, .. }
            | AbilityRules::Emp { range, .. }
            | AbilityRules::PoisonCloud { range, .. }
            | AbilityRules::SlowCloud { range, .. }
            | AbilityRules::SpellAttack { range, .. }
            | AbilityRules::Deathtouch { range, .. }
            | AbilityRules::Blink { range, .. }
            | AbilityRules::ManaBurn { range, .. }
            | AbilityRules::Heal { range, .. } => Some(range),
            AbilityRules::Buff { range, .. } if !self.on_its_caster() => Some(range),
            _ => None,
        }
    }

    /// Whether it's a buff cast with no aim: on its caster, or on everyone around it.
    pub fn on_its_caster(&self) -> bool {
        matches!(self, AbilityRules::Buff { on: BuffOn::Myself, .. } | AbilityRules::Buff { on: BuffOn::Area, range: 0, .. })
    }

    /// Whether it's always on: nothing to cast, and nothing to pay.
    pub fn is_aura(&self) -> bool {
        matches!(self, AbilityRules::Buff { on: BuffOn::Aura, .. })
    }

    /// Whether it's an attack that costs something, and so can be switched off.
    pub fn switches(&self) -> bool {
        matches!(*self, AbilityRules::EnhancedAttack { mana, health, .. } if mana > 0 || health > 0)
    }
}

#[derive(Clone, Debug)]
pub struct AbilityInfo {
    pub name: String,
    /// The research that unlocks it, if any.
    pub research: Option<String>,
    pub rules: AbilityRules,
    /// Ticks before it can be used again. For abilities that last on their user
    /// (invisibility, Stim), counted from when the effect ends.
    pub cooldown: u32,
    /// The animation its cast plays, and the sprite's timing of it (`cast_anim`); none
    /// for what isn't cast.
    pub cast: Option<(AttackType, crate::art::Swing)>,
}

/// Which of its sprite's animations a unit plays to cast an ability. Henry (2026-12-20):
/// "I intend the special animation to be used for abilities. In some cases the melee or
/// ranged one may be more appropriate, I'll leave that to you to make your best attempt
/// at figuring that out." *Claude's rule* (design/cards.md, M7): special for what's on
/// the caster or around it and for help to allies; ranged for what's sent at an enemy or
/// a spot; melee for what's cast on an enemy within a tile. Passives, a worker's work,
/// healing (a channel, not a cast) and transformations (their own morph) aren't cast.
pub fn cast_anim(rules: &AbilityRules) -> Option<AttackType> {
    match rules {
        AbilityRules::Invisibility { .. } | AbilityRules::Stim { .. } | AbilityRules::Matrix { .. } => Some(AttackType::Special),
        AbilityRules::Lockdown { .. } | AbilityRules::Emp { .. } | AbilityRules::PoisonCloud { .. } | AbilityRules::SlowCloud { .. } => Some(AttackType::Ranged),
        AbilityRules::ManaBurn { .. } => Some(AttackType::Ranged),
        AbilityRules::Buff { on: BuffOn::Aura, .. } | AbilityRules::EnhancedAttack { .. } => None,
        AbilityRules::Buff { .. } | AbilityRules::Blink { .. } => Some(AttackType::Special),
        AbilityRules::SpellAttack { range, .. } | AbilityRules::Deathtouch { range, .. } => {
            Some(if *range <= TILE as i64 { AttackType::Melee } else { AttackType::Ranged })
        }
        AbilityRules::Detection | AbilityRules::Heal { .. } | AbilityRules::Worker | AbilityRules::Transform { .. } => None,
    }
}

/// What combat needs to know about a unit kind. Indexed like `World::kinds`.
#[derive(Clone, Debug)]
pub struct CombatKind {
    pub health: i64,
    /// Thousandths per tick.
    pub regen: i64,
    /// Start, max, and regen per tick, in thousandths.
    pub mana: Option<(i64, i64, i64)>,
    pub defenses: [i64; 3],
    /// Sub-pixels.
    pub sight: i64,
    /// The form it's drawn as (`art::form`).
    pub form: String,
    pub flies: bool,
    pub speed: f64,
    pub attacks: Vec<AttackRules>,
    pub abilities: Vec<AbilityInfo>,
    pub lifetime: Option<u32>,
    /// Research that changes it: research id, stat, amount per level.
    pub research: Vec<(String, Stat, f64)>,
}

impl CombatKind {
    pub fn detects(&self) -> bool {
        self.abilities.iter().any(|a| matches!(a.rules, AbilityRules::Detection))
    }
    /// The heal ability's index, amount, health per mana and range.
    pub fn heals(&self) -> Option<(usize, i64, i64, i64)> {
        self.abilities.iter().enumerate().find_map(|(i, a)| match a.rules {
            AbilityRules::Heal { amount, health_per_mana, range } => Some((i, amount, health_per_mana, range)),
            _ => None,
        })
    }

    /// The index of the first ability matching a test.
    pub fn ability_where(&self, test: impl Fn(&AbilityRules) -> bool) -> Option<usize> {
        self.abilities.iter().position(|a| test(&a.rules))
    }
}

/// What combat needs to know about a building kind. Indexed like `building_kinds`.
#[derive(Clone, Debug)]
pub struct BuildingCombat {
    pub defenses: [i64; 3],
    pub regen: i64,
    pub sight: i64,
    pub attacks: Vec<AttackRules>,
    pub detects: bool,
}

/// Builds the combat rules for every unit kind (in world order) and building kind.
pub(crate) fn combat_rules(factions: &[Faction], rules: &Rules) -> (Vec<CombatKind>, Vec<BuildingCombat>) {
    let offsets: Vec<usize> = factions
        .iter()
        .scan(0, |n, f| {
            let o = *n;
            *n += f.units.len();
            Some(o)
        })
        .collect();
    let unit_index = |fi: usize, id: &str| factions[fi].units.iter().position(|u| u.id == id).map(|i| offsets[fi] + i);
    let mut units = Vec::new();
    for (fi, f) in factions.iter().enumerate() {
        // Research that changes each unit.
        let mut research: Vec<(String, String, Stat, f64)> = Vec::new();
        for b in &f.buildings {
            for r in &b.research {
                for e in &r.effects {
                    for u in &e.units {
                        research.push((u.clone(), r.id.clone(), e.stat, e.add));
                    }
                }
            }
        }
        for u in &f.units {
            let form = crate::art::form(&u.sprite, u.movement.contains(&crate::data::Movement::Fly));
            let abilities: Vec<AbilityInfo> = u
                .abilities
                .iter()
                .map(|a| AbilityInfo {
                    cast: None,
                    cooldown: a.cooldown().map_or(0, |c| (c * TICKS_PER_SECOND as f64).round() as u32),
                    name: a.name().to_string(),
                    research: a.research().map(str::to_string),
                    rules: match a {
                        Ability::Build { .. } | Ability::Gather { .. } => AbilityRules::Worker,
                        Ability::Detection { .. } => AbilityRules::Detection,
                        Ability::Invisibility { mana_cost, duration, .. } => {
                            AbilityRules::Invisibility { mana: milli(*mana_cost), ticks: duration.map(ticks) }
                        }
                        Ability::Stim { health_cost, mana_cost, attack_speed_percent, move_speed_percent, duration, .. } => AbilityRules::Stim {
                            health: milli(*health_cost),
                            mana: milli(*mana_cost),
                            attack_percent: attack_speed_percent.round() as i64,
                            move_percent: move_speed_percent.round() as i64,
                            ticks: ticks(*duration),
                        },
                        Ability::Heal { health_per_mana, amount, range, .. } => AbilityRules::Heal {
                            amount: milli(*amount),
                            health_per_mana: milli(*health_per_mana),
                            range: tiles(*range),
                        },
                        Ability::Lockdown { mana_cost, range, duration, condition, .. } => {
                            AbilityRules::Lockdown { mana: milli(*mana_cost), range: tiles(*range), ticks: ticks(*duration), condition: *condition }
                        }
                        Ability::DefensiveMatrix { mana_cost, range, absorbs, duration, .. } => {
                            AbilityRules::Matrix { mana: milli(*mana_cost), range: tiles(*range), absorbs: milli(*absorbs), ticks: ticks(*duration) }
                        }
                        Ability::Emp { mana_cost, range, radius, .. } => AbilityRules::Emp { mana: milli(*mana_cost), range: tiles(*range), radius: tiles(*radius) },
                        Ability::PoisonCloud { mana_cost, range, radius, damage, duration, can_kill, .. } => {
                            let t = ticks(*duration);
                            AbilityRules::PoisonCloud {
                                mana: milli(*mana_cost),
                                range: tiles(*range),
                                radius: tiles(*radius),
                                per_tick: milli(*damage) / t as i64,
                                ticks: t,
                                can_kill: *can_kill,
                            }
                        }
                        Ability::SlowCloud { mana_cost, range, radius, move_percent, attack_percent, duration, .. } => AbilityRules::SlowCloud {
                            mana: milli(*mana_cost),
                            range: tiles(*range),
                            radius: tiles(*radius),
                            move_percent: move_percent.round() as i64,
                            attack_percent: attack_percent.round() as i64,
                            ticks: ticks(*duration),
                        },
                        Ability::SpellAttack { mana_cost, range, damage, attack_type, .. } => {
                            AbilityRules::SpellAttack { mana: milli(*mana_cost), range: tiles(*range), damage: milli(*damage), kind: *attack_type }
                        }
                        Ability::Deathtouch { mana_cost, range, percent, targets, summons, .. } => AbilityRules::Deathtouch {
                            mana: milli(*mana_cost),
                            range: tiles(*range),
                            permille: (percent * 10.0).round() as i64,
                            targets: *targets,
                            summons: summons.as_ref().and_then(|s| unit_index(fi, &s.unit).map(|k| (k, s.count))),
                        },
                        Ability::EnhancedAttack { mana_cost, health_cost, damage_percent, effects, .. } => AbilityRules::EnhancedAttack {
                            mana: milli(*mana_cost),
                            health: milli(*health_cost),
                            damage_percent: damage_percent.round() as i64,
                            effects: effects.iter().map(EffectRules::from_data).collect(),
                        },
                        Ability::Blink { mana_cost, range, .. } => AbilityRules::Blink { mana: milli(*mana_cost), range: tiles(*range) },
                        Ability::ManaBurn { mana_cost, range, amount, damage_per_mana, .. } => {
                            AbilityRules::ManaBurn { mana: milli(*mana_cost), range: tiles(*range), amount: milli(*amount), per_mana: milli(*damage_per_mana) }
                        }
                        Ability::Buff { on, raises, mana_cost, range, radius, duration, .. } => AbilityRules::Buff {
                            mana: milli(*mana_cost),
                            on: *on,
                            range: tiles(*range),
                            radius: tiles(*radius),
                            raises: Raised::from_data(raises),
                            ticks: ticks(*duration),
                        },
                        Ability::Transform { into, .. } => AbilityRules::Transform { into: into.iter().filter_map(|i| unit_index(fi, i)).collect() },
                    },
                })
                .map(|a| AbilityInfo { cast: cast_anim(&a.rules).and_then(|k| form.swing(k).map(|sw| (k, sw.clone()))), ..a })
                .collect();
            units.push(CombatKind {
                health: milli(u.health),
                regen: per_tick(u.health_regen),
                mana: u.mana.map(|m| (milli(m.start), milli(m.max), per_tick(m.regen))),
                defenses: permille(&u.defenses),
                sight: tiles(u.sight),
                form: crate::art::form(&u.sprite, u.movement.contains(&crate::data::Movement::Fly)).name.clone(),
                flies: u.movement.contains(&crate::data::Movement::Fly),
                speed: u.speed,
                attacks: {
                    // Each attack's animation, from its sprite (Henry, 2026-12-10: attack
                    // timing "bound to the art").
                    let flies = u.movement.contains(&crate::data::Movement::Fly);
                    let form = crate::art::form(&u.sprite, flies);
                    u.attacks
                        .iter()
                        .map(|a| AttackRules { swing: form.attack(a.kind, u.speed == 0.0).cloned(), ..AttackRules::from_data(a) })
                        .collect()
                },
                abilities,
                lifetime: u.lifetime.map(ticks),
                research: research.iter().filter(|r| r.0 == u.id).map(|r| (r.1.clone(), r.2, r.3)).collect(),
            });
        }
    }
    let mut buildings = Vec::new();
    for f in factions {
        for b in &f.buildings {
            buildings.push(BuildingCombat {
                defenses: permille(&rules.building_defenses),
                regen: per_tick(b.health_regen),
                sight: tiles(b.sight),
                attacks: {
                    let air_only = b.attacks.iter().all(|a| matches!(a.targets, Targets::Air));
                    b.attacks.iter().map(|a| AttackRules {
                        swing: Some(crate::art::tower_swing(air_only)),
                        ..AttackRules::from_data(a)
                    }).collect()
                },
                detects: b.detection,
            });
        }
    }
    (units, buildings)
}

/// Something that can be attacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    Unit(u32),
    Building(u32),
}

/// What a spell is aimed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastTarget {
    Myself,
    Unit(u32),
    Building(u32),
    Point(Pos),
}

/// A unit's combat order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// Fights back and attacks what comes into sight, but doesn't wander off.
    Idle,
    /// Moves, ignoring enemies.
    Move(Pos),
    /// Moves, fighting whatever it meets on the way.
    AttackMove(Pos),
    /// Attacks one thing until it's gone.
    Attack(Target),
    /// Stays put, firing at what comes into range.
    Hold,
    /// Moves into range of a spell's target, then casts.
    Cast { ability: usize, target: CastTarget },
}

/// A unit's state in combat.
#[derive(Clone, Debug)]
pub struct Fighter {
    /// Thousandths.
    pub hp: i64,
    pub mana: i64,
    pub cooldowns: Vec<u32>,
    pub order: Order,
    pub target: Option<Target>,
    pub chased_at: u64,
    /// Damage per tick, ticks left, whether it can kill.
    pub poisons: Vec<(i64, u32, bool)>,
    /// Move and attack slowing (percent), ticks left.
    pub slow: Option<(i64, i64, u32)>,
    /// Stacks, defense lost per stack (permille), attack slowing per stack (percent), ticks left.
    pub weaken: (u32, i64, i64, u32),
    /// Attack and move bonus (percent), ticks left.
    pub stim: Option<(i64, i64, u32)>,
    /// Buffs on it, and what they raise together (the most of each).
    pub buffs: Vec<Buffed>,
    pub raised: Raised,
    /// The attacks that cost something that it's been told not to pay for, a bit for each
    /// ability's index.
    pub switched_off: u32,
    /// Ticks before each ability can be used again, by ability index.
    pub ability_cooldowns: Vec<u32>,
    /// Damage it still absorbs, ticks left.
    pub matrix: Option<(i64, u32)>,
    /// Ticks left locked down.
    pub locked: u32,
    /// Invisible: ticks left, or `UNTIL_ATTACK`.
    pub invisible: Option<u32>,
    /// Turning into another kind: the kind, and ticks left.
    pub morph: Option<(usize, u32)>,
    /// Ticks since it appeared, for a limited lifetime.
    pub age: u32,
    /// Healing, for Medics: the unit being healed.
    pub healing: Option<u32>,
    /// When it last chose a target or fired, so a unit that can't get at its
    /// target picks another.
    pub busy_at: u64,
    /// Attacks under way, until their hits land or their shots leave.
    pub swings: Vec<Swing>,
    /// An ability being cast, until it takes effect.
    pub casting: Option<Casting>,
}

impl Fighter {
    /// Standing still to strike or to cast (Henry, 2026-12-20, "Yes, to the strike"): from
    /// an attack's start to its strike or launch frame, the last of them for a burst, and
    /// from a cast's start to the frame it takes effect at. Its orders wait meanwhile, and
    /// it gives way as a stopped unit does (`world::Unit::rooted`).
    pub fn rooted(&self) -> bool {
        !self.swings.is_empty() || self.casting.is_some()
    }
}

/// An ability being cast: the unit plays its cast's animation (`cast_anim`) at the
/// animation's own speed, and the ability takes effect at its strike or launch frame,
/// or halfway through a special. It starts once any attack under way has struck.
#[derive(Clone, Debug, PartialEq)]
pub struct Casting {
    pub ability: usize,
    pub target: CastTarget,
    pub anim: AttackType,
    /// The tick its animation starts, and the tick it takes effect.
    pub started: u64,
    pub at: u64,
}

/// An attack under way: its animation plays until its strike or launch frame. A burst or
/// pairs (`art::Volley`) is a swing for each of its projectiles, each with its share of the
/// damage.
#[derive(Clone, Debug, PartialEq)]
pub struct Swing {
    /// The unit's kind as it started, and which of its attacks.
    pub kind: usize,
    pub attack: usize,
    /// Which of the attack's projectiles it throws, from 0.
    pub shot: u32,
    pub target: Target,
    /// The tick it started, and the tick its hit lands or its shot leaves.
    pub started: u64,
    pub at: u64,
    pub damage: i64,
    pub range: i64,
    /// The enhanced attacks in it, paid for as it started: a bit for each ability's index.
    pub enhanced: u32,
}

/// A projectile in the air: its damage lands when it arrives (Henry, 2026-12-10: "the
/// projectiles should deal damage when they hit"). It follows its target, and is
/// wasted if the target's gone by then.
#[derive(Clone, Debug)]
pub struct Shot {
    pub owner: u8,
    /// Who threw it, which of its attack's projectiles it is (from 0: a burst's or a pair's
    /// leave from two places by turns), and the projectile's art.
    pub source: Target,
    /// Source kind at launch. A shot can outlive its shooter or a building upgrade.
    pub kind: usize,
    pub shot: u32,
    pub projectile: String,
    pub flight: crate::art::Flight,
    pub attack: AttackRules,
    /// Whether mana, and health, was paid for it (`Swing::enhanced`).
    pub paid: [bool; 2],
    pub from: Pos,
    pub from_r: i64,
    pub target: Target,
    /// Where its target is, or last was.
    pub aim: Pos,
    pub launched: u64,
    pub arrives: u64,
    pub damage: i64,
    pub range: i64,
}

/// A beam (the raptor's eye beam), kept while it shows so that it can be drawn: its damage
/// was done as it left (`art`). It follows its target while the target's there.
#[derive(Clone, Debug)]
pub struct Beam {
    pub owner: u8,
    /// Who fired it, and the projectile's art.
    pub unit: u32,
    pub projectile: String,
    pub target: Target,
    pub from: Pos,
    /// Where its target is, or last was.
    pub aim: Pos,
    pub launched: u64,
    /// The tick it's gone, faded.
    pub until: u64,
}

/// One player's view of the map.
#[derive(Clone, Debug)]
pub struct Vision {
    /// The epoch in which each tile was last seen.
    pub seen: Vec<u32>,
    pub explored: Vec<bool>,
    pub epoch: u32,
}

/// Where a target is, how big, and whether it flies.
#[derive(Clone, Copy, Debug)]
struct Spot {
    pos: Pos,
    /// For units: radius. For buildings: the footprint.
    radius: i64,
    rect: Option<(i32, i32, i32, i32)>,
    flies: bool,
    owner: u8,
}

impl Game {
    // ---- Stats, with research ----

    /// Research levels add up: the stat's bonus for this player's unit kind.
    pub fn bonus(&self, owner: u8, kind: usize, stat: Stat) -> f64 {
        let p = self.player(owner);
        self.combat_kinds[kind].research.iter().filter(|r| r.1 == stat).map(|r| r.2 * *p.research.get(&r.0).unwrap_or(&0) as f64).sum()
    }

    pub fn max_mana(&self, owner: u8, kind: usize) -> i64 {
        self.combat_kinds[kind].mana.map_or(0, |m| m.1 + milli(self.bonus(owner, kind, Stat::MaxMana)))
    }

    pub fn sight(&self, owner: u8, kind: usize) -> i64 {
        self.combat_kinds[kind].sight + tiles(self.bonus(owner, kind, Stat::Sight))
    }

    /// Range research doesn't lengthen melee (Henry, 2026-12-09).
    pub fn attack_range(&self, owner: u8, kind: usize, a: &AttackRules) -> i64 {
        if a.kind == AttackType::Melee {
            return a.range;
        }
        // (Research takes it no further than the furthest an attack can reach.)
        (a.range + tiles(self.bonus(owner, kind, Stat::Range))).min(tiles(crate::data::MOST_RANGE).max(a.range))
    }

    pub fn attack_damage(&self, owner: u8, kind: usize, a: &AttackRules) -> i64 {
        a.damage + milli(self.bonus(owner, kind, Stat::Damage))
    }

    /// A unit's reach with an attack now, buffs and all. (Melee reaches no further.)
    pub fn unit_attack_range(&self, id: u32, owner: u8, kind: usize, a: &AttackRules) -> i64 {
        let range = self.attack_range(owner, kind, a);
        let more = self.fighters.get(&id).map_or(0, |f| f.raised.range);
        if more == 0 || a.kind == AttackType::Melee { range } else { (range + more).min(tiles(crate::data::MOST_RANGE).max(range)) }
    }

    /// A unit's damage with an attack now, buffs and all, before any attack it pays for.
    pub fn unit_attack_damage(&self, id: u32, owner: u8, kind: usize, a: &AttackRules) -> i64 {
        self.attack_damage(owner, kind, a) * (100 + self.fighters.get(&id).map_or(0, |f| f.raised.damage_percent)) / 100
    }

    /// Attack speed as a percentage: research, Stim and buffs speed it up, slowing and
    /// weakening slow it down.
    pub(crate) fn attack_speed(&self, id: u32, owner: u8, kind: usize) -> i64 {
        let f = &self.fighters[&id];
        let mut pct = 100 + self.bonus(owner, kind, Stat::AttackSpeedPercent).round() as i64;
        if let Some((a, _, _)) = f.stim {
            pct += a;
        }
        pct += f.raised.attack_percent;
        if let Some((_, a, _)) = f.slow {
            pct = pct * (100 - a).max(10) / 100;
        }
        let (stacks, _, a, _) = f.weaken;
        pct = pct * (100 - a * stacks as i64).max(10) / 100;
        pct.max(10)
    }

    pub(crate) fn speed_percent(&self, id: u32, owner: u8, kind: usize) -> u32 {
        let base = self.combat_kinds[kind].speed;
        let f = &self.fighters[&id];
        let mut pct: i64 = if base > 0.0 { ((base + self.bonus(owner, kind, Stat::Speed)) * 100.0 / base).round() as i64 } else { 100 };
        if let Some((_, m, _)) = f.stim {
            pct = pct * (100 + m) / 100;
        }
        pct = pct * (100 + f.raised.move_percent) / 100;
        if let Some((m, _, _)) = f.slow {
            pct = pct * (100 - m).max(0) / 100;
        }
        if f.locked > 0 || f.morph.is_some() {
            pct = 0;
        }
        pct.max(0) as u32
    }

    /// Defenses in tenths of a percent, after research, buffs and weakening. Research
    /// and buffs take them no higher than the most a defense can be.
    pub fn unit_defenses(&self, id: u32, owner: u8, kind: usize) -> [i64; 3] {
        let add = (self.bonus(owner, kind, Stat::Defense) * 10.0).round() as i64;
        let f = &self.fighters[&id];
        let (stacks, per, _, _) = f.weaken;
        let own = self.combat_kinds[kind].defenses;
        let d: [i64; 3] = std::array::from_fn(|i| own[i] + f.raised.defenses[i]);
        let most = (crate::data::MOST_DEFENSE * 10.0).round() as i64;
        d.map(|v| ((v + add).min(most) - per * stacks as i64).clamp(0, most))
    }

    pub fn max_hp(&self, kind: usize) -> i64 {
        self.combat_kinds[kind].health
    }

    // ---- Orders ----

    fn new_fighter(&self, owner: u8, kind: usize) -> Fighter {
        let ck = &self.combat_kinds[kind];
        Fighter {
            hp: ck.health,
            mana: ck.mana.map_or(0, |m| m.0.min(self.max_mana(owner, kind))),
            cooldowns: vec![0; ck.attacks.len()],
            order: Order::Idle,
            target: None,
            chased_at: 0,
            poisons: Vec::new(),
            slow: None,
            weaken: (0, 0, 0, 0),
            stim: None,
            buffs: Vec::new(),
            raised: Raised::default(),
            switched_off: 0,
            ability_cooldowns: vec![0; ck.abilities.len()],
            matrix: None,
            locked: 0,
            invisible: None,
            morph: None,
            age: 0,
            healing: None,
            busy_at: 0,
            swings: Vec::new(),
            casting: None,
        }
    }

    /// Makes sure every unit on the map has a fighter, and none that's gone does.
    pub(crate) fn sync_fighters(&mut self) {
        for i in 0..self.world.units.len() {
            let (id, owner, kind) = (self.world.units[i].id, self.world.units[i].owner, self.world.units[i].kind);
            if !self.fighters.contains_key(&id) {
                let f = self.new_fighter(owner, kind);
                self.fighters.insert(id, f);
            }
        }
        if self.fighters.len() != self.world.units.len() {
            let world = &self.world;
            self.fighters.retain(|id, _| world.unit(*id).is_some());
        }
    }

    /// Puts a unit on the map for a player, counting its supply.
    pub fn spawn_unit(&mut self, owner: u8, kind: usize, pos: Pos) -> u32 {
        let id = self.world.spawn(kind, owner, pos);
        self.player_mut(owner).supply_used2 += self.units[kind].supply2;
        let f = self.new_fighter(owner, kind);
        self.fighters.insert(id, f);
        id
    }

    pub fn fighter(&self, id: u32) -> Option<&Fighter> {
        self.fighters.get(&id)
    }

    /// Ordering a worker to fight takes it off its work.
    fn take_off_work(&mut self, id: u32) {
        if self.tasks.contains_key(&id) {
            self.leave_gathering(id);
            self.tasks.remove(&id);
        }
    }

    fn set_order(&mut self, ids: &[u32], order: Order) {
        for &id in ids {
            self.take_off_work(id);
            if let Some(f) = self.fighters.get_mut(&id) {
                f.order = order.clone();
                f.target = None;
                f.healing = None;
            }
        }
    }

    /// Moves units as a group, ignoring enemies.
    pub fn order_move_units(&mut self, ids: &[u32], to: Pos) {
        self.set_order(ids, Order::Move(to));
        self.world.order_move(ids, to);
    }

    /// Moves units as a group, fighting whatever they meet.
    pub fn order_attack_move(&mut self, ids: &[u32], to: Pos) {
        self.set_order(ids, Order::AttackMove(to));
        self.world.order_move(ids, to);
    }

    /// Attacks one target.
    pub fn order_attack(&mut self, ids: &[u32], target: Target) {
        self.set_order(ids, Order::Attack(target));
        for &id in ids {
            if let Some(f) = self.fighters.get_mut(&id) {
                f.target = Some(target);
            }
        }
    }

    /// Sends a worker that was ordered about back to gathering.
    pub fn resume_work(&mut self, id: u32) {
        if self.jobs.contains_key(&id) && !self.tasks.contains_key(&id) {
            self.world.order_stop(&[id]);
            if let Some(f) = self.fighters.get_mut(&id) {
                f.order = Order::Idle;
                f.target = None;
            }
            self.tasks.insert(id, crate::game::Task::Idle);
        }
    }

    pub fn order_hold(&mut self, ids: &[u32]) {
        self.set_order(ids, Order::Hold);
        self.world.order_stop(ids);
    }

    pub fn order_stop_units(&mut self, ids: &[u32]) {
        self.set_order(ids, Order::Idle);
        self.world.order_stop(ids);
    }

    // ---- Where things are ----

    fn spot(&self, t: Target) -> Option<Spot> {
        match t {
            Target::Unit(id) => {
                let u = self.world.unit(id)?;
                let f = self.fighters.get(&id)?;
                if u.hidden || f.hp <= 0 {
                    return None;
                }
                let k = &self.world.kinds[u.kind];
                Some(Spot { pos: u.pos, radius: k.radius as i64, rect: None, flies: k.flies(), owner: u.owner })
            }
            Target::Building(id) => {
                let b = self.building(id)?;
                if b.hp <= 0 {
                    return None;
                }
                let k = &self.building_kinds[b.kind];
                Some(Spot {
                    pos: self.building_center(b),
                    radius: 0,
                    rect: Some((b.x * TILE, b.y * TILE, k.w * TILE, k.h * TILE)),
                    flies: false,
                    owner: b.owner,
                })
            }
        }
    }

    /// Edge-to-edge distance from a circle to a target.
    fn gap(from: Pos, from_r: i64, to: &Spot) -> i64 {
        match to.rect {
            Some(r) => (dist_to_rect(from, r) - from_r).max(0),
            None => (from.dist(to.pos) - from_r - to.radius).max(0),
        }
    }

    /// How far a unit of a kind has to reach for a target: edge to edge, and nothing for a
    /// building it's right up against. (One a tile wide or more can't stand on the tiles next
    /// to a building, so it never got as near as its edge says. A Bullfrog by itself never
    /// struck a main building at all, and thirty of the big ones landed a quarter to a third
    /// of their blows: 2026-12-23. Henry: "yes, fix it as part of this round.")
    fn reach_to(&self, kind: usize, from: Pos, to: &Spot) -> i64 {
        let k = &self.world.kinds[kind];
        match to.rect {
            Some(r) if !k.flies() && k.wide() && dist_to_rect(from, r) <= k.against() as i64 + AGAINST => 0,
            _ => Game::gap(from, k.radius as i64, to),
        }
    }

    // ---- Sight ----

    pub fn visible(&self, player: u8, tx: i32, ty: i32) -> bool {
        let w = self.world.map.width() as i32;
        if tx < 0 || ty < 0 || tx >= w || ty >= self.world.map.height() as i32 {
            return false;
        }
        if self.player(player).sees_all {
            return true;
        }
        let v = &self.vision[player as usize - 1];
        v.seen[(ty * w + tx) as usize] == v.epoch
    }

    pub fn explored(&self, player: u8, tx: i32, ty: i32) -> bool {
        let w = self.world.map.width() as i32;
        tx >= 0 && ty >= 0 && tx < w && ty < self.world.map.height() as i32 && self.vision[player as usize - 1].explored[(ty * w + tx) as usize]
    }

    /// Works out what each player can see, now. A game does this for itself as it
    /// steps; this is for a field that's just been set up, so that whoever looks at
    /// it before its first step isn't looking at nothing.
    pub fn see_now(&mut self) {
        self.update_vision();
    }

    fn update_vision(&mut self) {
        let (w, h) = (self.world.map.width() as i32, self.world.map.height() as i32);
        let mut eyes: Vec<(u8, Pos, i64, u8)> = Vec::new();
        for u in &self.world.units {
            if u.hidden {
                continue;
            }
            let (tx, ty) = u.pos.tile();
            let level = if self.world.kinds[u.kind].flies() { 3 } else { self.heights[(ty.clamp(0, h - 1) * w + tx.clamp(0, w - 1)) as usize] };
            eyes.push((u.owner, u.pos, self.sight(u.owner, u.kind), level));
        }
        for b in &self.buildings {
            let c = self.building_center(b);
            let (tx, ty) = c.tile();
            eyes.push((b.owner, c, self.building_combat[b.kind].sight, self.heights[(ty * w + tx) as usize]));
        }
        for v in self.vision.iter_mut() {
            v.epoch += 1;
        }
        for (owner, pos, sight, level) in eyes {
            let v = &mut self.vision[owner as usize - 1];
            let r = (sight / TILE as i64) as i32 + 1;
            let farther = (sight + 1) * (sight + 1);
            let (cx, cy) = pos.tile();
            for ty in (cy - r).max(0)..=(cy + r).min(h - 1) {
                for tx in (cx - r).max(0)..=(cx + r).min(w - 1) {
                    let i = (ty * w + tx) as usize;
                    // (Most of what a unit in an army sees, another has seen already.)
                    // Low ground can't see up onto high ground.
                    if v.seen[i] == v.epoch || self.heights[i] > level || Pos::tile_center(tx, ty).dist2(pos) >= farther {
                        continue;
                    }
                    v.seen[i] = v.epoch;
                    v.explored[i] = true;
                }
            }
        }
    }

    /// Whether any of a player's detectors covers a point.
    pub fn detected(&self, player: u8, p: Pos) -> bool {
        self.world.units.iter().any(|u| {
            u.owner == player
                && !u.hidden
                && self.combat_kinds[u.kind].detects()
                && self.fighters.get(&u.id).is_some_and(|f| f.morph.is_none())
                && u.pos.dist(p) <= self.sight(player, u.kind)
        }) || self.buildings.iter().any(|b| {
            b.owner == player && b.complete && self.building_combat[b.kind].detects && self.building_center(b).dist(p) <= self.building_combat[b.kind].sight
        })
    }

    /// Whether a unit is invisible.
    pub fn invisible(&self, id: u32) -> bool {
        self.fighters.get(&id).is_some_and(|f| f.invisible.is_some())
    }

    /// Whether a player can see a target well enough to attack it.
    pub fn can_see(&self, player: u8, t: Target) -> bool {
        let Some(s) = self.spot(t) else { return false };
        if s.owner == player {
            return true;
        }
        match t {
            Target::Unit(id) => {
                let (tx, ty) = s.pos.tile();
                self.visible(player, tx, ty) && (!self.invisible(id) || self.detected(player, s.pos))
            }
            Target::Building(_) => {
                let (x, y, w, h) = s.rect.unwrap();
                (y / TILE..(y + h) / TILE).any(|ty| (x / TILE..(x + w) / TILE).any(|tx| self.visible(player, tx, ty)))
            }
        }
    }

    // ---- The tick ----

    /// One tick of combat: timers and effects, sight, units and buildings fighting,
    /// and the dead removed.
    pub(crate) fn step_combat(&mut self) {
        self.sync_fighters();
        self.step_effects();
        if self.world.tick.is_multiple_of(VISION_EVERY) {
            self.update_vision();
        }
        let grid = self.unit_grid();
        let ids: Vec<u32> = self.fighters.keys().copied().collect();
        for id in ids {
            self.step_fighter(id, &grid);
        }
        for bi in 0..self.buildings.len() {
            self.step_building_attacks(bi, &grid);
        }
        self.step_swings();
        self.step_casts();
        self.step_shots();
        for (source, t, kind, damage, effects) in std::mem::take(&mut self.pending_hits) {
            self.deal(Some(source), t, kind, damage, &effects);
        }
        self.step_lifelink();
        self.remove_dead();
        // Speeds, and who stands still to strike or cast, for the world's movement step.
        for i in 0..self.world.units.len() {
            let (id, owner, kind) = (self.world.units[i].id, self.world.units[i].owner, self.world.units[i].kind);
            let pct = self.speed_percent(id, owner, kind);
            self.world.units[i].speed_percent = pct;
            self.world.units[i].rooted = self.fighters.get(&id).is_some_and(Fighter::rooted);
        }
    }

    /// Regeneration, mana, poison, timers, lifetimes and transformations.
    fn step_effects(&mut self) {
        let ids: Vec<u32> = self.fighters.keys().copied().collect();
        for id in ids {
            let u = self.world.unit(id).unwrap();
            let (owner, kind) = (u.owner, u.kind);
            let ck = &self.combat_kinds[kind];
            let (max_hp, regen, mana_regen, lifetime) = (ck.health, ck.regen, ck.mana.map_or(0, |m| m.2), ck.lifetime);
            let max_mana = self.max_mana(owner, kind);
            let f = self.fighters.get_mut(&id).unwrap();
            if f.hp > 0 {
                f.hp = (f.hp + regen + f.raised.regen).min(max_hp);
            }
            f.mana = (f.mana + mana_regen).min(max_mana);
            for c in f.ability_cooldowns.iter_mut() {
                *c = c.saturating_sub(1);
            }
            let mut ended = (false, false);
            if let Some(t) = f.invisible
                && t != UNTIL_ATTACK
            {
                f.invisible = if t <= 1 { None } else { Some(t - 1) };
                ended.0 = f.invisible.is_none();
            }
            for p in f.poisons.iter_mut() {
                let floor = if p.2 { i64::MIN } else { MILLI };
                if f.hp > floor {
                    f.hp = (f.hp - p.0).max(floor.min(f.hp));
                }
                p.1 -= 1;
            }
            f.poisons.retain(|p| p.1 > 0);
            if let Some(s) = f.slow.as_mut() {
                s.2 -= 1;
                if s.2 == 0 {
                    f.slow = None;
                }
            }
            if f.weaken.3 > 0 {
                f.weaken.3 -= 1;
                if f.weaken.3 == 0 {
                    f.weaken = (0, 0, 0, 0);
                }
            }
            if let Some(s) = f.stim.as_mut() {
                s.2 -= 1;
                if s.2 == 0 {
                    f.stim = None;
                    ended.1 = true;
                }
            }
            if !f.buffs.is_empty() {
                for b in f.buffs.iter_mut() {
                    b.ticks -= 1;
                }
                let before = f.buffs.len();
                f.buffs.retain(|b| b.ticks > 0);
                if f.buffs.len() != before {
                    f.raised = raised_by(&self.combat_kinds, &f.buffs);
                }
            }
            if let Some(m) = f.matrix.as_mut() {
                m.1 -= 1;
                if m.1 == 0 || m.0 <= 0 {
                    f.matrix = None;
                }
            }
            if f.locked > 0 {
                f.locked -= 1;
            }
            for c in f.cooldowns.iter_mut() {
                *c = c.saturating_sub(1);
            }
            f.age += 1;
            if lifetime.is_some_and(|l| f.age >= l) {
                f.hp = 0;
            }
            if ended.0 {
                self.start_cooldown_of(id, |r| matches!(r, AbilityRules::Invisibility { .. }));
            }
            if ended.1 {
                self.start_cooldown_of(id, |r| matches!(r, AbilityRules::Stim { .. }));
            }
            let f = self.fighters.get_mut(&id).unwrap();
            if let Some((into, left)) = f.morph {
                if left <= 1 {
                    self.finish_morph(id, into);
                } else {
                    self.fighters.get_mut(&id).unwrap().morph = Some((into, left - 1));
                }
            }
        }
        self.step_auras();
        // Buildings regenerate once finished.
        for b in self.buildings.iter_mut() {
            if b.complete && b.hp > 0 {
                let k = &self.building_kinds[b.kind];
                b.hp = (b.hp + self.building_combat[b.kind].regen).min(k.hp);
            }
        }
    }

    /// Whether a player has what an ability waits for.
    pub(crate) fn unlocked(&self, owner: u8, a: &AbilityInfo) -> bool {
        a.research.as_ref().is_none_or(|r| self.player(owner).research.get(r).copied().unwrap_or(0) > 0)
    }

    /// Puts a buff on a unit, or starts its time over if it has it.
    pub(crate) fn give_buff(&mut self, id: u32, kind: usize, ability: usize, ticks: u32) {
        let Some(f) = self.fighters.get_mut(&id) else { return };
        match f.buffs.iter_mut().find(|b| (b.kind, b.ability) == (kind, ability)) {
            Some(b) => b.ticks = b.ticks.max(ticks),
            None => {
                f.buffs.push(Buffed { kind, ability, ticks });
                f.raised = raised_by(&self.combat_kinds, &f.buffs);
            }
        }
    }

    /// Auras: a buff on every unit of its side within reach of a unit that has one, itself
    /// too, which stays on for as long as they're there.
    fn step_auras(&mut self) {
        if !self.world.tick.is_multiple_of(AURA_EVERY) {
            return;
        }
        let mut auras: Vec<(u8, Pos, i64, usize, usize)> = Vec::new();
        for u in &self.world.units {
            if u.hidden || self.fighters.get(&u.id).is_none_or(|f| f.hp <= 0 || f.morph.is_some()) {
                continue;
            }
            for (ai, a) in self.combat_kinds[u.kind].abilities.iter().enumerate() {
                if let AbilityRules::Buff { on: BuffOn::Aura, radius, .. } = a.rules
                    && self.unlocked(u.owner, a)
                {
                    auras.push((u.owner, u.pos, radius, u.kind, ai));
                }
            }
        }
        for (owner, at, radius, kind, ai) in auras {
            for id in self.friends_near(owner, at, radius) {
                self.give_buff(id, kind, ai, AURA_EVERY as u32);
            }
        }
    }

    /// A side's units (not inside buildings) whose edge is within a radius of a point.
    pub(crate) fn friends_near(&self, owner: u8, p: Pos, radius: i64) -> Vec<u32> {
        self.world
            .units
            .iter()
            .filter(|u| u.owner == owner && !u.hidden && p.dist(u.pos) - self.world.kinds[u.kind].radius as i64 <= radius)
            .map(|u| u.id)
            .collect()
    }

    /// Pays for the enhanced attacks a unit has on and can pay for, as one of its attacks
    /// starts. Which they are, a bit for each ability's index, and how much more damage
    /// they do (percent). One that costs health never takes the last of it.
    fn enhance(&mut self, id: u32, owner: u8, kind: usize) -> (u32, i64) {
        let (mut which, mut more, mut mana, mut health) = (0, 0, 0, 0);
        let f = &self.fighters[&id];
        for (ai, a) in self.combat_kinds[kind].abilities.iter().enumerate() {
            if let AbilityRules::EnhancedAttack { mana: m, health: h, damage_percent, .. } = a.rules
                && f.switched_off & (1 << ai) == 0
                && f.mana >= mana + m
                && (h == 0 || f.hp > health + h)
                && self.unlocked(owner, a)
            {
                which |= 1 << ai;
                more += damage_percent;
                mana += m;
                health += h;
            }
        }
        if mana > 0 || health > 0 {
            let f = self.fighters.get_mut(&id).unwrap();
            f.mana -= mana;
            f.hp -= health;
        }
        (which, more)
    }

    /// Gives back what an attack that was called off before it struck had been paid.
    fn refund(&mut self, id: u32, kind: usize, enhanced: u32) {
        let (max_hp, max_mana) = (self.combat_kinds[kind].health, self.world.unit(id).map_or(0, |u| self.max_mana(u.owner, kind)));
        let Some(f) = self.fighters.get_mut(&id) else { return };
        for (ai, a) in self.combat_kinds[kind].abilities.iter().enumerate() {
            if let AbilityRules::EnhancedAttack { mana, health, .. } = a.rules
                && enhanced & (1 << ai) != 0
            {
                f.mana = (f.mana + mana).min(max_mana);
                f.hp = (f.hp + health).min(max_hp);
            }
        }
    }

    /// What lifelink heals, once every hit of the tick has landed: a unit that died of one
    /// isn't saved by its own, whichever came first.
    fn step_lifelink(&mut self) {
        for (t, heal) in std::mem::take(&mut self.pending_heals) {
            match t {
                Target::Unit(id) => {
                    let Some(max) = self.world.unit(id).map(|u| self.combat_kinds[u.kind].health) else { continue };
                    if let Some(f) = self.fighters.get_mut(&id).filter(|f| f.hp > 0) {
                        f.hp = (f.hp + heal).min(max);
                    }
                }
                Target::Building(id) => {
                    if let Some(bi) = self.building_index(id).filter(|&bi| self.buildings[bi].hp > 0) {
                        let max = self.building_kinds[self.buildings[bi].kind].hp;
                        self.buildings[bi].hp = (self.buildings[bi].hp + heal).min(max);
                    }
                }
            }
        }
    }

    /// Units by spatial cell, for finding targets.
    fn unit_grid(&self) -> Grid {
        let cell = GRID_TILES * TILE;
        let w = (self.world.map.width() as i32 + GRID_TILES - 1) / GRID_TILES;
        let h = (self.world.map.height() as i32 + GRID_TILES - 1) / GRID_TILES;
        let at = |u: &crate::world::Unit| (!u.hidden).then(|| (u.pos.y.div_euclid(cell).clamp(0, h - 1) * w + u.pos.x.div_euclid(cell).clamp(0, w - 1)) as usize);
        Grid { cells: Cells::new((w * h) as usize, self.world.units.iter().map(at)), w, h, cell }
    }

    /// Whether an attack could hit a target, ignoring range.
    fn attack_fits(&self, owner: u8, a: &AttackRules, t: Target) -> bool {
        self.spot(t).is_some_and(|s| s.owner != owner && a.hits(s.flies)) && self.can_see(owner, t)
    }

    /// The best target in reach for a unit or building: threats first, then other
    /// units, then buildings; nearest first.
    #[allow(clippy::too_many_arguments)]
    fn acquire(&self, owner: u8, kind: Option<usize>, pos: Pos, radius: i64, attacks: &[(AttackRules, i64)], reach: i64, can_move: bool, grid: &Grid) -> Option<Target> {
        let mut best: Option<((u8, i64), Target)> = None;
        let mut consider = |t: Target, s: &Spot, prio: u8| {
            // A quick check before the square root.
            if s.rect.is_none() && pos.dist2(s.pos) > (reach + radius + s.radius).pow(2) {
                return;
            }
            let d = kind.map_or_else(|| Game::gap(pos, radius, s), |k| self.reach_to(k, pos, s));
            if d > reach {
                return;
            }
            let ok = attacks.iter().any(|(a, range)| a.hits(s.flies) && (can_move || (d <= *range && d >= a.min_range)));
            if !ok {
                return;
            }
            let key = (prio, d);
            if best.as_ref().is_none_or(|(k, bt)| key < *k || (key == *k && t < *bt)) {
                best = Some((key, t));
            }
        };
        let r = (reach + 2 * TILE as i64) as i32;
        let (cx0, cy0) = ((pos.x - r).div_euclid(grid.cell).clamp(0, grid.w - 1), (pos.y - r).div_euclid(grid.cell).clamp(0, grid.h - 1));
        let (cx1, cy1) = ((pos.x + r).div_euclid(grid.cell).clamp(0, grid.w - 1), (pos.y + r).div_euclid(grid.cell).clamp(0, grid.h - 1));
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                for &i in grid.cells.of((cy * grid.w + cx) as usize) {
                    let u = &self.world.units[i as usize];
                    if u.owner == owner {
                        continue;
                    }
                    let t = Target::Unit(u.id);
                    if !self.can_see(owner, t) {
                        continue;
                    }
                    let Some(s) = self.spot(t) else { continue };
                    let ck = &self.combat_kinds[u.kind];
                    let threat = !ck.attacks.is_empty() || ck.abilities.iter().any(|a| a.rules.mana() > 0);
                    consider(t, &s, if threat { 0 } else { 1 });
                }
            }
        }
        for b in &self.buildings {
            if b.owner == owner {
                continue;
            }
            let t = Target::Building(b.id);
            if !self.can_see(owner, t) {
                continue;
            }
            let Some(s) = self.spot(t) else { continue };
            let prio = if self.building_combat[b.kind].attacks.is_empty() { 2 } else { 0 };
            consider(t, &s, prio);
        }
        best.map(|(_, t)| t)
    }

    /// Whether a unit under this order stays where it is: told to HOLD, or idle with its
    /// player's idle units holding (`Player::idle_holds`).
    fn holds(&self, owner: u8, order: &Order) -> bool {
        *order == Order::Hold || (*order == Order::Idle && self.player(owner).idle_holds)
    }

    fn step_fighter(&mut self, id: u32, grid: &Grid) {
        let Some(u) = self.world.unit(id) else { return };
        let (owner, kind, pos, hidden, moving) = (u.owner, u.kind, u.pos, u.hidden, u.is_moving());
        let f = &self.fighters[&id];
        if hidden || f.hp <= 0 || f.morph.is_some() {
            return;
        }
        // In a jump: nothing else until it's landed (`crate::jump`).
        if u.jump.is_some() {
            self.fighters.get_mut(&id).unwrap().healing = None;
            return;
        }
        if f.locked > 0 {
            self.world.order_stop(&[id]);
            return;
        }
        // Casting: nothing else until it takes effect.
        if f.casting.is_some() {
            return;
        }
        let order = f.order.clone();
        let mut target = f.target;
        // Workers at work don't fight unless told to.
        if order == Order::Idle && self.tasks.contains_key(&id) {
            return;
        }
        match &order {
            Order::Move(_) => {
                if !moving {
                    self.fighters.get_mut(&id).unwrap().order = Order::Idle;
                }
                return;
            }
            Order::Cast { ability, target } => {
                self.step_cast(id, *ability, *target);
                return;
            }
            _ => {}
        }
        let radius = self.world.kinds[kind].radius as i64;
        let can_move = self.world.kinds[kind].mask != 0;
        if let Some(heal) = self.combat_kinds[kind].heals() {
            self.step_healer(id, heal, grid);
            if self.fighters[&id].healing.is_some() {
                return;
            }
        }
        let attacks: Vec<(AttackRules, i64)> =
            self.combat_kinds[kind].attacks.iter().map(|a| (a.clone(), self.unit_attack_range(id, owner, kind, a))).collect();
        // Drop a target that's gone, out of sight, or (for a unit that can't move)
        // out of range.
        if let Some(t) = target {
            let keep = attacks.iter().any(|(a, _)| self.attack_fits(owner, a, t));
            if !keep {
                target = None;
                if matches!(order, Order::Attack(_)) {
                    self.fighters.get_mut(&id).unwrap().order = Order::Idle;
                }
            }
        }
        if attacks.is_empty() {
            target = None;
        }
        let look = (self.world.tick + id as u64).is_multiple_of(LOOK_EVERY);
        if target.is_none() && look && !attacks.is_empty() && !matches!(order, Order::Attack(_)) {
            let max_range = attacks.iter().map(|(_, r)| *r).max().unwrap_or(0);
            let holds = self.holds(owner, &order);
            let reach = if holds || !can_move { max_range } else { max_range.max(self.sight(owner, kind)) };
            target = self.acquire(owner, Some(kind), pos, radius, &attacks, reach, can_move && !holds, grid);
            if target.is_some() {
                self.fighters.get_mut(&id).unwrap().busy_at = self.world.tick;
            }
        }
        self.fighters.get_mut(&id).unwrap().target = target;
        let Some(t) = target else {
            // Nothing to fight: carry on with the order.
            if let Order::AttackMove(to) = order
                && !moving
            {
                if pos.dist(to) > 2 * TILE as i64 {
                    self.world.order_move(&[id], to);
                } else {
                    self.fighters.get_mut(&id).unwrap().order = Order::Idle;
                }
            }
            return;
        };
        let s = self.spot(t).unwrap();
        let d = self.reach_to(kind, pos, &s);
        let mut fired = false;
        let mut in_range = false;
        for (ai, (a, range)) in attacks.iter().enumerate() {
            if !a.hits(s.flies) || d > *range || d < a.min_range {
                continue;
            }
            in_range = true;
            if self.fighters[&id].cooldowns[ai] == 0 {
                let (enhanced, more) = self.enhance(id, owner, kind);
                let dmg = self.attack_damage(owner, kind, a) * (100 + self.fighters[&id].raised.damage_percent + more) / 100;
                let speed = self.attack_speed(id, owner, kind);
                let cooldown = (a.cooldown as i64 * 100 / speed).max(1) as u32;
                // Its animation plays to its strike or launch frame first: to each of its
                // projectiles' launches for a burst or pairs, each with an even share of the
                // damage. The same whichever way it faces (`art::TIMED`).
                let releases = a.swing.as_ref().map_or_else(|| vec![0], |sw| sw.releases(cooldown));
                let now = self.world.tick;
                let n = releases.len() as i64;
                for (k, windup) in releases.into_iter().enumerate() {
                    let share = dmg * (k as i64 + 1) / n - dmg * k as i64 / n;
                    if windup == 0 {
                        self.release(owner, Target::Unit(id), kind, ai, k as u32, enhanced, t, share, *range, pos, radius);
                    } else {
                        let swing = Swing { kind, attack: ai, shot: k as u32, target: t, started: now, at: now + windup as u64, damage: share, range: *range, enhanced };
                        self.fighters.get_mut(&id).unwrap().swings.push(swing);
                    }
                }
                let f = self.fighters.get_mut(&id).unwrap();
                f.cooldowns[ai] = cooldown;
                fired = true;
            }
        }
        if fired {
            // Henry's rule: attacking breaks invisibility.
            self.end_invisibility(id);
            let f = self.fighters.get_mut(&id).unwrap();
            f.busy_at = self.world.tick;
        }
        if in_range {
            if moving {
                self.world.order_stop(&[id]);
            }
        } else if can_move && !self.holds(owner, &order) {
            let f = self.fighters.get_mut(&id).unwrap();
            // Can't get at it (blocked by others): look for another target, unless
            // told to attack this one.
            if !matches!(order, Order::Attack(_)) && self.world.tick > f.busy_at + GIVE_UP {
                f.target = None;
                return;
            }
            if !moving || self.world.tick >= f.chased_at + CHASE_EVERY {
                f.chased_at = self.world.tick;
                match s.rect.filter(|_| self.world.kinds[kind].wide()).and_then(|r| self.place_to_strike(id, r)) {
                    // (Right up to a building, for one that couldn't reach it from the tile
                    // nearest its middle.)
                    Some(p) => self.world.order_up_to(id, p),
                    None => self.world.order_chase(id, s.pos),
                }
            }
        } else {
            self.fighters.get_mut(&id).unwrap().target = None;
        }
    }

    /// Where a big unit goes to strike a building: the nearest place against it that others of
    /// its side who are there already leave free, or with none free the nearest there is.
    fn place_to_strike(&self, id: u32, rect: (i32, i32, i32, i32)) -> Option<Pos> {
        let u = self.world.unit(id)?;
        let there: Vec<(Pos, i64)> = self
            .world
            .units
            .iter()
            .filter(|o| o.id != id && o.owner == u.owner && !o.hidden && !o.is_moving())
            .map(|o| (o, &self.world.kinds[o.kind]))
            .filter(|(o, k)| !k.flies() && dist_to_rect(o.pos, rect) <= k.against() as i64 + AGAINST)
            .map(|(o, k)| (o.pos, k.radius as i64))
            .collect();
        self.place_against(id, rect, &there).or_else(|| self.place_against(id, rect, &[]))
    }

    /// Ends a unit's invisibility, if it has any, and starts its cooldown.
    pub(crate) fn end_invisibility(&mut self, id: u32) {
        if self.fighters.get(&id).is_some_and(|f| f.invisible.is_some()) {
            self.fighters.get_mut(&id).unwrap().invisible = None;
            self.start_cooldown_of(id, |r| matches!(r, AbilityRules::Invisibility { .. }));
        }
    }

    /// Puts the unit's first ability matching a test on its cooldown.
    pub(crate) fn start_cooldown_of(&mut self, id: u32, test: impl Fn(&AbilityRules) -> bool) {
        let Some(u) = self.world.unit(id) else { return };
        let ck = &self.combat_kinds[u.kind];
        if let Some(ai) = ck.ability_where(test) {
            let c = ck.abilities[ai].cooldown;
            self.fighters.get_mut(&id).unwrap().ability_cooldowns[ai] = c;
        }
    }

    /// Medics: heal the nearest hurt friendly unit in sight.
    fn step_healer(&mut self, id: u32, (ai, amount, health_per_mana, range): (usize, i64, i64, i64), grid: &Grid) {
        let u = self.world.unit(id).unwrap();
        let (owner, pos, radius) = (u.owner, u.pos, self.world.kinds[u.kind].radius as i64);
        let order = self.fighters[&id].order.clone();
        if !matches!(order, Order::Idle | Order::AttackMove(_) | Order::Hold) || self.fighters[&id].mana <= 0 {
            self.fighters.get_mut(&id).unwrap().healing = None;
            return;
        }
        let hurt = |g: &Game, other: u32| -> bool {
            g.world.unit(other).is_some_and(|o| o.owner == owner && !o.hidden && other != id)
                && g.fighters.get(&other).is_some_and(|f| f.hp > 0 && f.hp < g.combat_kinds[g.world.unit(other).unwrap().kind].health && f.morph.is_none())
        };
        let mut patient = self.fighters[&id].healing.filter(|&p| hurt(self, p));
        if patient.is_none() && (self.world.tick + id as u64).is_multiple_of(LOOK_EVERY) {
            let sight = self.sight(owner, u.kind);
            let mut best: Option<(i64, u32)> = None;
            for cell in grid.around(pos, sight) {
                for &i in grid.cells.of(cell) {
                    let o = &self.world.units[i as usize];
                    if !hurt(self, o.id) {
                        continue;
                    }
                    let d = pos.dist(o.pos);
                    if d <= sight && best.is_none_or(|(bd, bid)| (d, o.id) < (bd, bid)) {
                        best = Some((d, o.id));
                    }
                }
            }
            patient = best.map(|b| b.1);
        }
        self.fighters.get_mut(&id).unwrap().healing = patient;
        let Some(p) = patient else { return };
        let pu = self.world.unit(p).unwrap();
        let (ppos, pr, pkind) = (pu.pos, self.world.kinds[pu.kind].radius as i64, pu.kind);
        let d = (pos.dist(ppos) - radius - pr).max(0);
        if d > range {
            if !self.holds(owner, &order) {
                let f = self.fighters.get_mut(&id).unwrap();
                if !self.world.unit(id).unwrap().is_moving() || self.world.tick >= f.chased_at + CHASE_EVERY {
                    f.chased_at = self.world.tick;
                    self.world.order_chase(id, ppos);
                }
            } else {
                self.fighters.get_mut(&id).unwrap().healing = None;
            }
            return;
        }
        self.world.order_stop(&[id]);
        if self.fighters[&id].ability_cooldowns[ai] > 0 {
            return;
        }
        let max = self.combat_kinds[pkind].health;
        let mana = self.fighters[&id].mana;
        let missing = max - self.fighters[&p].hp;
        let can = mana * health_per_mana / MILLI;
        let heal = amount.min(missing).min(can).max(0);
        if heal > 0 {
            self.combat_events.push(self.world.tick, CombatEvent::Cast {
                caster: id, kind: self.world.unit(id).unwrap().kind, ability: ai,
                target: CastTarget::Unit(p), at: ppos,
            });
        }
        self.fighters.get_mut(&p).unwrap().hp += heal;
        let cost = (heal * MILLI + health_per_mana - 1) / health_per_mana;
        let cooldown = self.combat_kinds[self.world.unit(id).unwrap().kind].abilities[ai].cooldown;
        let f = self.fighters.get_mut(&id).unwrap();
        f.mana = (mana - cost).max(0);
        f.ability_cooldowns[ai] = cooldown;
    }

    fn step_building_attacks(&mut self, bi: usize, grid: &Grid) {
        let b = &self.buildings[bi];
        if !b.complete || b.hp <= 0 {
            return;
        }
        let bc = &self.building_combat[b.kind];
        if bc.attacks.is_empty() {
            return;
        }
        let (owner, pos) = (b.owner, self.building_center(b));
        let k = &self.building_kinds[b.kind];
        // Ranges from a building are from its edge: treat it as a circle about its size.
        let radius = (k.w.min(k.h) * TILE / 2) as i64;
        let attacks: Vec<(AttackRules, i64)> = bc.attacks.iter().map(|a| (a.clone(), a.range)).collect();
        let max_range = attacks.iter().map(|(_, r)| *r).max().unwrap_or(0);
        let mut target = b.target.filter(|&t| attacks.iter().any(|(a, _)| self.attack_fits(owner, a, t)));
        if let Some(t) = target {
            let s = self.spot(t).unwrap();
            if Game::gap(pos, radius, &s) > max_range {
                target = None;
            }
        }
        if target.is_none() {
            target = self.acquire(owner, None, pos, radius, &attacks, max_range, false, grid);
        }
        let (id, kind, now) = (b.id, b.kind, self.world.tick);
        self.buildings[bi].target = target;
        let candidate = target.and_then(|t| self.spot(t).map(|s| (t, Game::gap(pos, radius, &s), s)));
        for (ai, (a, range)) in attacks.iter().enumerate() {
            if self.buildings[bi].cooldowns[ai] == 0
                && let Some((t, d, s)) = &candidate
                && a.hits(s.flies) && *d <= *range && *d >= a.min_range
            {
                let windup = a.swing.as_ref().expect("tower attack animation").ticks_to(a.cooldown);
                let b = &mut self.buildings[bi];
                b.cooldowns[ai] = a.cooldown;
                b.swings[ai] = Some(crate::game::BuildingSwing {
                    started: now, at: now + windup as u64, target: *t, aim: s.pos,
                });
            }
            let b = &mut self.buildings[bi];
            b.cooldowns[ai] = b.cooldowns[ai].saturating_sub(1);
            let Some(sw) = b.swings[ai].filter(|sw| now <= sw.at) else { continue };
            // Like a ranged unit, finish winding up on the original target even
            // if it moved out of range. A lost target cancels before launch.
            let Some(s) = self.spot(sw.target) else {
                self.buildings[bi].swings[ai] = None;
                self.buildings[bi].cooldowns[ai] = 0;
                continue;
            };
            self.buildings[bi].swings[ai] = Some(crate::game::BuildingSwing { aim: s.pos, ..sw });
            if now == sw.at {
                self.release(owner, Target::Building(id), kind, ai, ai as u32, 0, sw.target, a.damage, *range, pos, radius);
            }
        }
    }

    /// Attacks whose animations reach their strike or launch frame this tick. A melee
    /// hit lands if its target is still within reach (half a tile's slack, as targets
    /// shift); a shot leaves if its target is still there. A unit that's died, hidden,
    /// been locked down or changed kind since starting doesn't finish.
    fn step_swings(&mut self) {
        let now = self.world.tick;
        let ids: Vec<u32> = self.fighters.iter().filter(|(_, f)| f.swings.iter().any(|s| s.at <= now)).map(|(id, _)| *id).collect();
        for id in ids {
            let f = self.fighters.get_mut(&id).unwrap();
            let (due, rest): (Vec<Swing>, Vec<Swing>) = std::mem::take(&mut f.swings).into_iter().partition(|s| s.at <= now);
            f.swings = rest;
            let (hp, locked, morph) = (f.hp, f.locked, f.morph.is_some());
            let Some(u) = self.world.unit(id) else { continue };
            let (owner, kind, pos, hidden) = (u.owner, u.kind, u.pos, u.hidden);
            if hp <= 0 || locked > 0 || morph || hidden {
                continue;
            }
            let radius = self.world.kinds[kind].radius as i64;
            let mut off: Vec<(usize, u64)> = Vec::new();
            for sw in due {
                if sw.kind != kind || off.contains(&(sw.attack, sw.started)) {
                    continue;
                }
                // A target gone before the strike or launch: the attack's called off, and the
                // unit can attack again at once (Claude's choice: otherwise units that
                // picked the same target waste whole attacks on it). The rest of a burst or
                // pairs goes with it, so the unit doesn't start again for each.
                let Some(spot) = self.spot(sw.target) else {
                    off.push((sw.attack, sw.started));
                    if let Some(f) = self.fighters.get_mut(&id) {
                        f.swings.retain(|o| (o.attack, o.started) != (sw.attack, sw.started));
                        if let Some(c) = f.cooldowns.get_mut(sw.attack) {
                            *c = 0;
                        }
                    }
                    if sw.shot == 0 {
                        self.refund(id, kind, sw.enhanced);
                    }
                    continue;
                };
                let a = &self.combat_kinds[kind].attacks[sw.attack];
                if a.kind == AttackType::Melee && self.reach_to(kind, pos, &spot) > sw.range + TILE as i64 / 2 {
                    continue;
                }
                self.release(owner, Target::Unit(id), kind, sw.attack, sw.shot, sw.enhanced, sw.target, sw.damage, sw.range, pos, radius);
            }
        }
    }

    /// An attack at its strike or launch frame: a projectile leaves (the attack's `shot`-th,
    /// for a burst or pairs), or the hit lands. A beam does its damage as it leaves.
    #[allow(clippy::too_many_arguments)]
    fn release(
        &mut self, owner: u8, source: Target, kind: usize, ai: usize, shot: u32, enhanced: u32, t: Target,
        damage: i64, range: i64, from: Pos, from_r: i64,
    ) {
        let a = match source {
            Target::Unit(_) => {
                let mut a = self.combat_kinds[kind].attacks[ai].clone();
                for (i, info) in self.combat_kinds[kind].abilities.iter().enumerate() {
                    if let AbilityRules::EnhancedAttack { effects, .. } = &info.rules
                        && enhanced & (1 << i) != 0
                    {
                        a.effects.extend(effects.iter().cloned());
                    }
                }
                // Only the first projectile of a unit's volley carries its effects, but each
                // heals for what it takes.
                if shot > 0 {
                    a.effects.retain(|e| matches!(e, EffectRules::Lifelink { .. }));
                }
                a
            }
            Target::Building(_) => self.building_combat[kind].attacks[ai].clone(),
        };
        let mut paid = [false; 2];
        if let Target::Unit(_) = source {
            for (i, info) in self.combat_kinds[kind].abilities.iter().enumerate() {
                if let AbilityRules::EnhancedAttack { mana, health, .. } = info.rules
                    && enhanced & (1 << i) != 0
                {
                    paid = [paid[0] || mana > 0, paid[1] || health > 0];
                }
            }
        }
        match a.swing.as_ref().and_then(|s| s.projectile.clone()) {
            Some((projectile, crate::art::Flight::Beam { hold, fade })) => {
                let Some(spot) = self.spot(t) else { return };
                let now = self.world.tick;
                let Target::Unit(id) = source else { unreachable!("only units have beams") };
                self.beams.push(Beam { owner, unit: id, projectile, target: t, from, aim: spot.pos, launched: now, until: now + (hold + fade) as u64 });
                self.fire(Target::Unit(id), owner, from, from_r, &a, paid, range, damage, t, None);
            }
            Some((projectile, flight)) => {
                let Some(spot) = self.spot(t) else { return };
                let px = from.dist(spot.pos) / crate::terrain::SUB as i64;
                let now = self.world.tick;
                self.shots.push(Shot {
                    owner, source, kind, shot, projectile, flight, attack: a, paid, from, from_r, target: t, aim: spot.pos,
                    launched: now, arrives: now + flight.ticks(px) as u64, damage, range,
                });
            }
            None => self.fire(source, owner, from, from_r, &a, paid, range, damage, t, None),
        }
    }

    /// Projectiles: each follows its target, and on arriving deals its attack's damage
    /// where the target is, or (for an area attack) where it last was. Beams follow their
    /// targets too, until they've faded.
    fn step_shots(&mut self) {
        let now = self.world.tick;
        let mut beams = std::mem::take(&mut self.beams);
        beams.retain(|b| b.until > now);
        for b in &mut beams {
            if let Some(spot) = self.spot(b.target) {
                b.aim = spot.pos;
            }
        }
        self.beams = beams;
        let mut shots = std::mem::take(&mut self.shots);
        for s in &mut shots {
            if let Some(spot) = self.spot(s.target) {
                s.aim = spot.pos;
            }
        }
        let (due, rest): (Vec<Shot>, Vec<Shot>) = shots.into_iter().partition(|s| s.arrives <= now);
        self.shots = rest;
        for s in due {
            self.fire(s.source, s.owner, s.from, s.from_r, &s.attack, s.paid,
                s.range, s.damage, s.target, Some(s.aim));
        }
    }

    /// Fires one attack: works out what it hits and deals the damage.
    /// An area attack whose target is gone (a shot that arrives after its target died)
    /// lands at `at`, where the target last was.
    #[allow(clippy::too_many_arguments)]
    fn fire(
        &mut self, source: Target, owner: u8, from: Pos, from_r: i64, a: &AttackRules, paid: [bool; 2], range: i64,
        damage: i64, t: Target, at: Option<Pos>,
    ) {
        let primary = match (self.spot(t), at) {
            (Some(s), _) => s,
            (None, Some(pos)) if a.area.is_some() => Spot { pos, radius: 0, rect: None, flies: false, owner },
            _ => return,
        };
        let mut hits: Vec<(Target, i64)> = vec![(t, MILLI)];
        if let Some((shape, r, full)) = a.area {
            let enemies = self.enemies_in(owner, a);
            // Rings, as in Brood War: full damage out to the full-damage radius, half
            // out to halfway from there to the edge, and a quarter beyond.
            let share = |d: i64| {
                if d <= full {
                    MILLI
                } else if d <= (full + r) / 2 {
                    MILLI / 2
                } else {
                    MILLI / 4
                }
            };
            match shape {
                AreaShape::Splash => {
                    for (et, s) in &enemies {
                        let d = Game::gap(primary.pos, 0, s);
                        if *et != t && d <= r {
                            hits.push((*et, share(d)));
                        }
                    }
                }
                AreaShape::Cone => {
                    let (dx, dy) = ((primary.pos.x - from.x) as i64, (primary.pos.y - from.y) as i64);
                    for (et, s) in &enemies {
                        let (ex, ey) = ((s.pos.x - from.x) as i64, (s.pos.y - from.y) as i64);
                        let d = Game::gap(primary.pos, 0, s);
                        if *et != t && d <= r && dx * ex + dy * ey > 0 {
                            hits.push((*et, share(d)));
                        }
                    }
                }
                AreaShape::Line => {
                    let (dx, dy) = ((primary.pos.x - from.x) as i64, (primary.pos.y - from.y) as i64);
                    let len = crate::terrain::isqrt((dx * dx + dy * dy) as u64) as i64;
                    if len > 0 {
                        let reach = range + from_r;
                        for (et, s) in &enemies {
                            if *et == t {
                                continue;
                            }
                            let (ex, ey) = ((s.pos.x - from.x) as i64, (s.pos.y - from.y) as i64);
                            let along = (dx * ex + dy * ey) / len;
                            let across = (dx * ey - dy * ex).abs() / len;
                            if along >= 0 && along <= reach + s.radius && across <= r + s.radius {
                                hits.push((*et, MILLI));
                            }
                        }
                    }
                }
                AreaShape::Bounce => {
                    // Each jump goes to the nearest enemy not yet hit, for a third of
                    // the damage before.
                    let mut last = primary.pos;
                    let mut share = MILLI * 9;
                    hits[0].1 = share;
                    for _ in 0..2 {
                        share /= 3;
                        let next = enemies
                            .iter()
                            .filter(|(et, s)| !hits.iter().any(|h| h.0 == *et) && Game::gap(last, 0, s) <= r)
                            .min_by_key(|(et, s)| (Game::gap(last, 0, s), *et));
                        let Some((et, s)) = next else { break };
                        hits.push((*et, share));
                        last = s.pos;
                    }
                }
            }
        }
        if self.combat_events.watching()
            && (a.kind == AttackType::Special || a.area.is_some() || !a.effects.is_empty() || paid != [false; 2])
        {
            let landed = hits.iter().filter_map(|&(t, _)| self.spot(t).map(|s| (t, s.pos))).collect();
            self.combat_events.push(self.world.tick, CombatEvent::Strike {
                source, from, at: primary.pos, kind: a.kind, area: a.area, reach: range + from_r,
                effects: a.effects.clone(), paid, hits: landed, travelled: at.is_some(),
            });
        }
        // Hits land at the end of the tick, after everyone has fired, so that who
        // goes first in a tick gives no advantage.
        let whole = hits[0].1;
        for (ht, share) in hits {
            self.pending_hits.push((source, ht, a.kind, damage * share / whole, a.effects.clone()));
        }
    }

    /// Every enemy unit and building an attack could hit, wherever it is.
    fn enemies_in(&self, owner: u8, a: &AttackRules) -> Vec<(Target, Spot)> {
        let mut out = Vec::new();
        for u in &self.world.units {
            if u.owner == owner || u.hidden {
                continue;
            }
            let t = Target::Unit(u.id);
            if let Some(s) = self.spot(t)
                && a.hits(s.flies)
            {
                out.push((t, s));
            }
        }
        if a.hits(false) {
            for b in &self.buildings {
                if b.owner != owner
                    && let Some(s) = self.spot(Target::Building(b.id))
                {
                    out.push((Target::Building(b.id), s));
                }
            }
        }
        out
    }

    /// Deals damage of one type, after defenses and Defensive Matrix, and puts on
    /// the attack's effects. `source` is who dealt it, for what heals them.
    pub(crate) fn deal(&mut self, source: Option<Target>, t: Target, kind: AttackType, damage: i64, effects: &[EffectRules]) {
        match t {
            Target::Unit(id) => {
                let Some(u) = self.world.unit(id) else { return };
                let (owner, ukind) = (u.owner, u.kind);
                let def = self.unit_defenses(id, owner, ukind)[type_index(kind)];
                let mut net = damage * (1000 - def) / 1000;
                let f = self.fighters.get_mut(&id).unwrap();
                if let Some(m) = f.matrix.as_mut() {
                    let absorbed = net.min(m.0);
                    m.0 -= absorbed;
                    net -= absorbed;
                }
                // The health it takes: none past the last of it.
                let taken = net.min(f.hp).max(0);
                f.hp -= net;
                for e in effects {
                    match *e {
                        EffectRules::Poison { per_tick, ticks, can_kill } => f.poisons.push((per_tick, ticks, can_kill)),
                        EffectRules::Slow { move_percent, attack_percent, ticks } => {
                            let s = f.slow.get_or_insert((move_percent, attack_percent, ticks));
                            *s = (s.0.max(move_percent), s.1.max(attack_percent), s.2.max(ticks));
                        }
                        EffectRules::Weaken { defense_permille, attack_percent, ticks, max_stacks } => {
                            f.weaken = ((f.weaken.0 + 1).min(max_stacks), defense_permille, attack_percent, ticks);
                        }
                        EffectRules::Lifelink { permille } => self.pending_heals.extend(source.map(|s| (s, taken * permille / 1000))),
                    }
                }
            }
            Target::Building(id) => {
                let Some(bi) = self.building_index(id) else { return };
                let def = self.building_combat[self.buildings[bi].kind].defenses[type_index(kind)];
                let net = damage * (1000 - def) / 1000;
                let taken = net.min(self.buildings[bi].hp).max(0);
                self.buildings[bi].hp -= net;
                for e in effects {
                    if let EffectRules::Lifelink { permille } = *e {
                        self.pending_heals.extend(source.map(|s| (s, taken * permille / 1000)));
                    }
                }
            }
        }
    }

    /// Takes away dead units and destroyed buildings.
    fn remove_dead(&mut self) {
        let dead: Vec<u32> = self.fighters.iter().filter(|(_, f)| f.hp <= 0).map(|(id, _)| *id).collect();
        for id in dead {
            self.kill_unit(id);
        }
        let ruined: Vec<u32> = self.buildings.iter().filter(|b| b.hp <= 0).map(|b| b.id).collect();
        for id in ruined {
            self.destroy_building(id);
        }
    }

    /// Takes a unit out of the game without its counting as a death: one that has
    /// left the field (a tower defense's runner that reached the way out).
    pub fn take_unit(&mut self, id: u32) {
        let Some(owner) = self.world.unit(id).map(|u| u.owner) else { return };
        let lost = self.player(owner).lost;
        self.kill_unit(id);
        self.deaths.pop();
        self.player_mut(owner).lost = lost;
    }

    pub(crate) fn kill_unit(&mut self, id: u32) {
        let Some(u) = self.world.unit(id) else { return };
        let (owner, kind) = (u.owner, u.kind);
        self.deaths.push(crate::game::Death { id, owner, kind, pos: u.pos });
        let mut supply = self.units[kind].supply2;
        if let Some(f) = self.fighters.get(&id)
            && let Some((into, _)) = f.morph
        {
            // Mid-transformation it already holds the new form's supply.
            supply = supply.max(self.units[into].supply2);
        }
        let p = self.player_mut(owner);
        p.supply_used2 = p.supply_used2.saturating_sub(supply);
        p.lost += 1;
        self.leave_gathering(id);
        self.tasks.remove(&id);
        self.jobs.remove(&id);
        self.world.despawn(id);
        self.fighters.remove(&id);
    }

    pub(crate) fn destroy_building(&mut self, id: u32) {
        let Some(bi) = self.building_index(id) else { return };
        let b = self.buildings.remove(bi);
        let k = &self.building_kinds[b.kind];
        self.world.set_blocked(b.x, b.y, k.w, k.h, false);
        if let Some(n) = b.node {
            self.nodes[n].building = None;
        }
        // Units under way give back their supply.
        let mut refund = 0;
        for a in &b.active {
            if let crate::game::Job::Train { kind, .. } = a.job {
                refund += self.units[kind].supply2;
            }
        }
        let p = self.player_mut(b.owner);
        p.supply_used2 = p.supply_used2.saturating_sub(refund);
        // A worker inside comes out; one building it stops.
        for w in b.inside.into_iter().chain(b.builder) {
            if let Some(u) = self.world.unit_mut(w) {
                u.hidden = false;
            }
            if self.tasks.contains_key(&w) {
                self.tasks.insert(w, crate::game::Task::Idle);
            }
        }
        for t in self.tasks.values_mut() {
            if let crate::game::Task::Gather { node: Some(n), .. } = t
                && b.node == Some(*n)
            {
                // Its workers choose again.
                *t = crate::game::Task::Idle;
            }
        }
        // Node counts follow the tasks.
        if let Some(n) = b.node {
            let count = self.tasks.values().filter(|t| matches!(t, crate::game::Task::Gather { node: Some(m), .. } if *m == n)).count() as u32;
            self.nodes[n].assigned = count;
            self.nodes[n].harvesters = 0;
            self.nodes[n].occupant = None;
        }
    }

    /// The winner: the only player with buildings left, once someone has none.
    pub fn winner(&self) -> Option<u8> {
        let alive: Vec<u8> = self.players.iter().filter(|p| self.buildings.iter().any(|b| b.owner == p.id)).map(|p| p.id).collect();
        if alive.len() == 1 && self.players.len() > 1 { Some(alive[0]) } else { None }
    }

}

/// What some buffs raise together: the most of each.
fn raised_by(kinds: &[CombatKind], buffs: &[Buffed]) -> Raised {
    buffs.iter().fold(Raised::default(), |r, b| match &kinds[b.kind].abilities[b.ability].rules {
        AbilityRules::Buff { raises, .. } => r.most(raises),
        _ => r,
    })
}

/// Things by the cell each is in, cell after cell in one list: a list for every cell was
/// a good part of what a tried fight spent its time making.
pub struct Cells {
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl Cells {
    /// Of `count` cells, the cell each thing is in, or `None` for one that's in none. In a
    /// cell they come in the order given.
    pub fn new(count: usize, cell_of: impl Iterator<Item = Option<usize>> + Clone) -> Cells {
        // (Where each cell starts, two on: it moves up to one on as they're put in.)
        let mut starts = vec![0u32; count + 2];
        for c in cell_of.clone().flatten() {
            starts[c + 2] += 1;
        }
        for c in 2..starts.len() {
            starts[c] += starts[c - 1];
        }
        let mut items = vec![0; starts[count + 1] as usize];
        for (i, c) in cell_of.enumerate() {
            if let Some(c) = c {
                items[starts[c + 1] as usize] = i as u32;
                starts[c + 1] += 1;
            }
        }
        Cells { starts, items }
    }

    /// The things in a cell, by their places in what was given.
    pub fn of(&self, cell: usize) -> &[u32] {
        &self.items[self.starts[cell] as usize..self.starts[cell + 1] as usize]
    }
}

/// Units by spatial cell.
pub(crate) struct Grid {
    pub cells: Cells,
    pub w: i32,
    pub h: i32,
    pub cell: i32,
}

impl Grid {
    /// The cells within `r` of a point.
    pub fn around(&self, p: Pos, r: i64) -> Vec<usize> {
        let r = r as i32 + self.cell;
        let (cx0, cy0) = ((p.x - r).div_euclid(self.cell).clamp(0, self.w - 1), (p.y - r).div_euclid(self.cell).clamp(0, self.h - 1));
        let (cx1, cy1) = ((p.x + r).div_euclid(self.cell).clamp(0, self.w - 1), (p.y + r).div_euclid(self.cell).clamp(0, self.h - 1));
        let mut out = Vec::new();
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                out.push((cy * self.w + cx) as usize);
            }
        }
        out
    }
}
