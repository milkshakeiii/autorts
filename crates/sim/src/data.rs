//! Game data: factions, their units and buildings, and the shared rules, read from
//! TOML files in `data/`.
//!
//! Units of measure everywhere: seconds, tiles (32 world pixels), tiles per second,
//! and percentages from 0 to 100. Ids are lower-case names like `siege_tank`, and
//! "wires" between rectangles (trains, requires, turns into, summons, builds) are
//! written as ids.

use serde::{Deserialize, Serialize};

/// A faction, or team: its units and buildings. A file of `data/teams`, say, one the player has
/// made, or one of the two kept for testing (`test_factions`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Faction {
    pub faction: FactionInfo,
    #[serde(default, rename = "unit", skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<Unit>,
    #[serde(default, rename = "building", skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<Building>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FactionInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modeled_on: Option<String>,
    /// Where each unit's and building's rectangle sits on the army-building
    /// screen, by id. Rectangles without a place get one when it opens.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub layout: std::collections::BTreeMap<String, [i32; 2]>,
    /// A faction made by filling in a template's sockets: the template's name.
    /// Its rectangles, wires and start counts stay as the template has them,
    /// and each item's points stay within its socket's maximum (Henry,
    /// 2026-12-08).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// What the template is: the game it comes from, and a line about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_about: Option<String>,
    /// The team color's name (see the client's `colors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_color: Option<String>,
}

/// A template's slot for one unit, building or research line: the most points
/// what's in it may be worth, and what the slot is for. `max` is `None` for a
/// form or summoned unit, which has no points of its own (it counts in the
/// points of what it comes from).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Socket {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    pub about: String,
    /// Not filled in yet, so not in the team: the item here is what filling it
    /// starts from (Henry, 2026-12-08: "I want the default to be an empty
    /// slate"; an empty socket is "Out until filled").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty: bool,
    /// Not opened yet, in a campaign's team: empty, and it can't be filled until
    /// the level that opens it is reached.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Its price stays as it is: matter, energy, supply and build time (for a
    /// research, its costs and time). A campaign level that hands a unit over
    /// free holds it so: there a higher price would buy points and cost nothing
    /// (Henry, 2026-12-19: "we should lock in the hero unit's cost for that
    /// level, and then probably open it up to be changed later"). A hero of hero
    /// survival is only ever handed over, so its price is always held, and
    /// nothing in its team has to make it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed_price: bool,
}

/// A cost in the two resources.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Cost {
    #[serde(default, skip_serializing_if = "is_zero_u")]
    pub matter: u32,
    #[serde(default, skip_serializing_if = "is_zero_u")]
    pub energy: u32,
}

impl Cost {
    pub fn total(&self) -> u32 {
        self.matter.saturating_add(self.energy)
    }

    pub fn is_zero(&self) -> bool {
        self.total() == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Resource {
    Matter,
    Energy,
}

/// The most a defense can be, in percent, research included: nothing is ever
/// out of an attack's reach altogether (points draft 5).
pub const MOST_DEFENSE: f64 = 90.0;

/// The furthest an attack can reach, in tiles, research included (points
/// draft 5): as far as the longest in Brood War's data, and as far as the
/// points rules count range.
pub const MOST_RANGE: f64 = 12.0;

/// Percentages of each attack type's damage that are blocked.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Defenses {
    pub melee: f64,
    pub ranged: f64,
    pub special: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mana {
    pub start: f64,
    pub max: f64,
    /// Per second.
    pub regen: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Movement {
    Walk,
    Climb,
    Swim,
    Fly,
}

/// How far every melee attack reaches, edge to edge, in tiles: players can't
/// change it (Henry, 2026-12-09: "i don't think we want to allow people to
/// change the range of melee attacks"), and range research doesn't lengthen
/// it.
pub const MELEE_RANGE: f64 = 0.5;

/// The least speed a unit that moves can have, in tiles per second (Henry,
/// 2026-12-18: "there should be a (very low) minimum speed"; the slowest unit
/// in the data, Brood War's Overlord, does 0.62).
pub const MIN_SPEED: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackType {
    Melee,
    Ranged,
    Special,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Targets {
    Ground,
    Air,
    Both,
}

/// A basic attack, or any attack a unit or building makes.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Attack {
    #[serde(rename = "type")]
    pub kind: AttackType,
    pub damage: f64,
    /// Seconds between attacks.
    pub cooldown: f64,
    /// Tiles.
    pub range: f64,
    /// Tiles; inside this the attack can't hit.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_range: f64,
    pub targets: Targets,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    /// Effects applied to whatever the attack hits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AreaShape {
    /// Everything within the radius of the target.
    Splash,
    /// A line from the attacker through the target; the radius is its half-width.
    Line,
    /// A cone in front of the attacker.
    Cone,
    /// Jumps to further targets within the radius, for less damage each time.
    Bounce,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub shape: AreaShape,
    pub radius: f64,
    /// Splash and cones: full damage out to this radius, half out to halfway from
    /// here to the edge, and a quarter beyond, as Brood War's rings work (Henry:
    /// "Splash damage can fall off", 2026-12-05). Without it, full damage everywhere
    /// in the area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_radius: Option<f64>,
}

/// An effect an attack puts on what it hits.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// Damage over time.
    Poison { damage: f64, duration: f64 },
    /// Slower movement and attacks.
    Slow { move_percent: f64, attack_percent: f64, duration: f64 },
    /// Lower defenses and slower attacks, stacking.
    Weaken { defense_percent: f64, attack_percent: f64, duration: f64, max_stacks: u32 },
    /// Heals the attacker this share of the health the attack takes (design/cards.md, N1).
    Lifelink { percent: f64 },
}

/// Who a buff is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BuffOn {
    /// Its caster.
    #[serde(rename = "self")]
    Myself,
    /// One unit of its caster's side, which may be the caster.
    Ally,
    /// Its side's units within the radius of a spot in range, or of its caster with no range.
    Area,
    /// Its side's units within the radius of its caster, for as long as they're there. It
    /// isn't cast, and costs nothing.
    Aura,
}

/// What a buff raises: any of them, by themselves or together. What one unit has from
/// several buffs is the most of each, not their sum, so the same buff twice is worth once.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Raises {
    #[serde(skip_serializing_if = "is_zero")]
    pub damage_percent: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub attack_speed_percent: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub move_speed_percent: f64,
    /// Tiles. (Melee reaches no further, as with research.)
    #[serde(skip_serializing_if = "is_zero")]
    pub attack_range: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub melee_defense: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub ranged_defense: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub special_defense: f64,
    /// Health a second.
    #[serde(skip_serializing_if = "is_zero")]
    pub health_regen: f64,
}

impl Raises {
    /// Each, with its key in the data.
    pub fn each(&self) -> [(&'static str, f64); 8] {
        [
            ("damage_percent", self.damage_percent),
            ("attack_speed_percent", self.attack_speed_percent),
            ("move_speed_percent", self.move_speed_percent),
            ("attack_range", self.attack_range),
            ("melee_defense", self.melee_defense),
            ("ranged_defense", self.ranged_defense),
            ("special_defense", self.special_defense),
            ("health_regen", self.health_regen),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildMode {
    /// The worker stays until the building is finished (Terran).
    Stays,
    /// The worker starts it and leaves (Protoss).
    Leaves,
    /// The worker becomes the building (Zerg).
    UsedUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sharing {
    OnePerNode,
    MultiplesOk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Deposit {
    CarryBack,
    Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LockdownCondition {
    Ground,
    Air,
    Water,
    LowMana,
    Big,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Summon {
    pub unit: String,
    pub count: u32,
}

/// An ability inside a unit. `research` names the research that unlocks it; without
/// one, the unit has it from the start. Every ability that's used has a `cooldown`
/// (Henry, 2026-12-05); the ones that work by themselves (building, gathering,
/// detection) don't.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Ability {
    Build { name: String, mode: BuildMode, buildings: Vec<String>, #[serde(default, skip_serializing_if = "Option::is_none")] research: Option<String> },
    Gather {
        name: String,
        resource: Resource,
        sharing: Sharing,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_per_node: Option<u32>,
        deposit: Deposit,
        /// Carry it back: how much one trip brings.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amount: Option<f64>,
        /// Carry it back: seconds spent gathering at the node each trip.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<f64>,
        /// Instant deposit: how much a second.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rate: Option<f64>,
        /// Gathers inside a building (Henry, 2026-12-18: "treat gathers-inside as a collection
        /// type, and gather-inside-able as a building type, and every worker with the
        /// collection type can gather inside every building with the building type. there's
        /// no need for a wire"): inside any finished building of its side's built on a node of
        /// its resource (`Building::on_node`). Files from before name the building (`at`),
        /// which reads as true.
        #[serde(default, alias = "at", deserialize_with = "inside_or_building", skip_serializing_if = "is_false")]
        inside: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    Detection { name: String, #[serde(default, skip_serializing_if = "Option::is_none")] research: Option<String> },
    /// Invisibility, the one kind (Henry, 2026-12-05): it costs mana (or none) and
    /// lasts a while, or until the unit attacks if `duration` is left out. Attacking
    /// always breaks it.
    Invisibility {
        name: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        mana_cost: f64,
        /// Seconds. Without it, it lasts until the unit attacks.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration: Option<f64>,
        /// Seconds before it can be used again, counted from when it ends.
        cooldown: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    Stim {
        name: String,
        health_cost: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        mana_cost: f64,
        attack_speed_percent: f64,
        move_speed_percent: f64,
        duration: f64,
        /// Seconds before it can be used again, counted from when it ends.
        cooldown: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    /// Heals a hurt friendly unit, spending mana: `amount` each time, up to once
    /// every `cooldown`.
    Heal { name: String, health_per_mana: f64, amount: f64, cooldown: f64, range: f64, #[serde(default, skip_serializing_if = "Option::is_none")] research: Option<String> },
    Lockdown {
        name: String,
        mana_cost: f64,
        range: f64,
        duration: f64,
        condition: LockdownCondition,
        cooldown: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    DefensiveMatrix { name: String, mana_cost: f64, range: f64, absorbs: f64, duration: f64, cooldown: f64, #[serde(default, skip_serializing_if = "Option::is_none")] research: Option<String> },
    Emp { name: String, mana_cost: f64, range: f64, radius: f64, cooldown: f64, #[serde(default, skip_serializing_if = "Option::is_none")] research: Option<String> },
    PoisonCloud {
        name: String,
        mana_cost: f64,
        range: f64,
        radius: f64,
        damage: f64,
        duration: f64,
        can_kill: bool,
        cooldown: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    SlowCloud {
        name: String,
        mana_cost: f64,
        range: f64,
        radius: f64,
        move_percent: f64,
        attack_percent: f64,
        duration: f64,
        cooldown: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    SpellAttack { name: String, mana_cost: f64, range: f64, damage: f64, attack_type: AttackType, cooldown: f64, #[serde(default, skip_serializing_if = "Option::is_none")] research: Option<String> },
    /// Damage of a percentage of the target's maximum health (special damage, so
    /// special defense cuts it).
    Deathtouch {
        name: String,
        mana_cost: f64,
        range: f64,
        percent: f64,
        targets: Targets,
        cooldown: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        summons: Option<Summon>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    /// An attack with more to it (design/cards.md, N1 and N5): each attack costs so much mana
    /// and health while its unit can pay, and does so much more damage and puts these
    /// effects on what it hits. It's on by itself, and one that costs something can be
    /// switched off. With no cost it's always on (Lifelink).
    EnhancedAttack {
        name: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        mana_cost: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        health_cost: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        damage_percent: f64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        effects: Vec<Effect>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    /// To a spot in range that its unit could walk or fly to (N3).
    Blink { name: String, mana_cost: f64, range: f64, cooldown: f64, #[serde(default, skip_serializing_if = "Option::is_none")] research: Option<String> },
    /// Takes up to so much mana from one enemy, and deals it this much damage for each
    /// (special damage, so special defense cuts it) (N4).
    ManaBurn {
        name: String,
        mana_cost: f64,
        range: f64,
        amount: f64,
        #[serde(default = "one_f", skip_serializing_if = "is_one_f")]
        damage_per_mana: f64,
        cooldown: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    /// Raises its side's units' numbers (N2): who it's on and what it raises are each their
    /// own choice, so any pair of them is an ability.
    Buff {
        name: String,
        on: BuffOn,
        raises: Raises,
        #[serde(default, skip_serializing_if = "is_zero")]
        mana_cost: f64,
        /// How far off an ally, or an area's middle, can be.
        #[serde(default, skip_serializing_if = "is_zero")]
        range: f64,
        /// An area's or an aura's.
        #[serde(default, skip_serializing_if = "is_zero")]
        radius: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        duration: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        cooldown: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        research: Option<String>,
    },
    /// Turns into another unit. A pair of forms that switch back and forth do so for
    /// free, in the quicker form's build time; otherwise the cost and time are the
    /// new form's.
    Transform { name: String, into: Vec<String>, cooldown: f64, #[serde(default, skip_serializing_if = "Option::is_none")] research: Option<String> },
}

impl Ability {
    pub fn name(&self) -> &str {
        match self {
            Ability::Build { name, .. }
            | Ability::Gather { name, .. }
            | Ability::Detection { name, .. }
            | Ability::Invisibility { name, .. }
            | Ability::Stim { name, .. }
            | Ability::Heal { name, .. }
            | Ability::Lockdown { name, .. }
            | Ability::DefensiveMatrix { name, .. }
            | Ability::Emp { name, .. }
            | Ability::PoisonCloud { name, .. }
            | Ability::SlowCloud { name, .. }
            | Ability::SpellAttack { name, .. }
            | Ability::Deathtouch { name, .. }
            | Ability::EnhancedAttack { name, .. }
            | Ability::Blink { name, .. }
            | Ability::ManaBurn { name, .. }
            | Ability::Buff { name, .. }
            | Ability::Transform { name, .. } => name,
        }
    }

    pub fn research(&self) -> Option<&str> {
        match self {
            Ability::Build { research, .. }
            | Ability::Gather { research, .. }
            | Ability::Detection { research, .. }
            | Ability::Invisibility { research, .. }
            | Ability::Stim { research, .. }
            | Ability::Heal { research, .. }
            | Ability::Lockdown { research, .. }
            | Ability::DefensiveMatrix { research, .. }
            | Ability::Emp { research, .. }
            | Ability::PoisonCloud { research, .. }
            | Ability::SlowCloud { research, .. }
            | Ability::SpellAttack { research, .. }
            | Ability::Deathtouch { research, .. }
            | Ability::EnhancedAttack { research, .. }
            | Ability::Blink { research, .. }
            | Ability::ManaBurn { research, .. }
            | Ability::Buff { research, .. }
            | Ability::Transform { research, .. } => research.as_deref(),
        }
    }

    /// The mana it costs to use, if any.
    pub fn mana_cost(&self) -> f64 {
        match self {
            Ability::Invisibility { mana_cost, .. }
            | Ability::Stim { mana_cost, .. }
            | Ability::Lockdown { mana_cost, .. }
            | Ability::DefensiveMatrix { mana_cost, .. }
            | Ability::Emp { mana_cost, .. }
            | Ability::PoisonCloud { mana_cost, .. }
            | Ability::SlowCloud { mana_cost, .. }
            | Ability::SpellAttack { mana_cost, .. }
            | Ability::EnhancedAttack { mana_cost, .. }
            | Ability::Blink { mana_cost, .. }
            | Ability::ManaBurn { mana_cost, .. }
            | Ability::Buff { mana_cost, .. }
            | Ability::Deathtouch { mana_cost, .. } => *mana_cost,
            _ => 0.0,
        }
    }

    /// The seconds before it can be used again, for abilities that are used.
    pub fn cooldown(&self) -> Option<f64> {
        match self {
            Ability::Invisibility { cooldown, .. }
            | Ability::Stim { cooldown, .. }
            | Ability::Heal { cooldown, .. }
            | Ability::Lockdown { cooldown, .. }
            | Ability::DefensiveMatrix { cooldown, .. }
            | Ability::Emp { cooldown, .. }
            | Ability::PoisonCloud { cooldown, .. }
            | Ability::SlowCloud { cooldown, .. }
            | Ability::SpellAttack { cooldown, .. }
            | Ability::Deathtouch { cooldown, .. }
            | Ability::Blink { cooldown, .. }
            | Ability::ManaBurn { cooldown, .. }
            | Ability::Buff { cooldown, .. }
            | Ability::Transform { cooldown, .. } => Some(*cooldown),
            Ability::Build { .. } | Ability::Gather { .. } | Ability::Detection { .. } | Ability::EnhancedAttack { .. } => None,
        }
    }

    /// Worker abilities (building, gathering) don't count toward the energy part of
    /// Henry's cost rule.
    pub fn is_worker_ability(&self) -> bool {
        matches!(self, Ability::Build { .. } | Ability::Gather { .. })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub id: String,
    pub name: String,
    pub health: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub health_regen: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana: Option<Mana>,
    pub defenses: Defenses,
    /// Tiles per second. Zero for units that can't move.
    pub speed: f64,
    /// Empty for units that can't move.
    pub movement: Vec<Movement>,
    pub sight: f64,
    /// The form it's drawn as (`art::forms`), which sets its circle and its attacks'
    /// timing. A flier is drawn as the form's flying twin, a walker as its ground twin.
    pub sprite: String,
    pub supply: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub supply_provided: f64,
    pub cost: Cost,
    /// Seconds.
    pub build_time: f64,
    /// Buildings that must exist, besides the one that trains it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero_u")]
    pub start_count: u32,
    /// Its skin color's name (see the client's `colors`): main color 1, on the beetles their
    /// shells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
    /// Its second skin color's name: main color 2, on the beetles their crystals and wings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin2: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket: Option<Socket>,
    /// Seconds before it dies on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<f64>,
    #[serde(default, rename = "attack", skip_serializing_if = "Vec::is_empty")]
    pub attacks: Vec<Attack>,
    #[serde(default, rename = "ability", skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<Ability>,
    /// Why this unit is exempt from Henry's cost rule, if it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_rule_exempt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    Land,
    Coast,
    Water,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stat {
    Damage,
    Range,
    /// All three defenses.
    Defense,
    Speed,
    Sight,
    MaxMana,
    AttackSpeedPercent,
}

/// What one level of a research does.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResearchEffect {
    pub units: Vec<String>,
    pub stat: Stat,
    pub add: f64,
}

/// A line inside a building: a research that unlocks abilities (named by the
/// abilities' `research` fields) or raises stats.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Research {
    pub id: String,
    pub name: String,
    pub cost: Cost,
    /// Seconds.
    pub time: f64,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub levels: u32,
    /// Added to the cost for each level after the first.
    #[serde(default, skip_serializing_if = "Cost::is_zero")]
    pub cost_per_level: Cost,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<ResearchEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket: Option<Socket>,
}

fn one() -> u32 {
    1
}

fn is_one(x: &u32) -> bool {
    *x == 1
}

fn is_one_f(x: &f64) -> bool {
    *x == 1.0
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

fn is_false(x: &bool) -> bool {
    !*x
}

/// A gatherer's `inside`, or the building an older file named in its place (`at`).
fn inside_or_building<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Inside(bool),
        Building(#[allow(dead_code)] String),
    }
    Ok(match Either::deserialize(d)? {
        Either::Inside(b) => b,
        Either::Building(_) => true,
    })
}

fn is_zero_u(x: &u32) -> bool {
    *x == 0
}

fn is_land(p: &Placement) -> bool {
    *p == Placement::Land
}

fn one_f() -> f64 {
    1.0
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    pub id: String,
    pub name: String,
    /// Optional artwork chosen in the designer. Omit for the usual role-based picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprite: Option<String>,
    /// Optional skin colours for the building artwork.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin2: Option<String>,
    /// Also sets the build time, through the rules' seconds per HP.
    pub hp: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub health_regen: f64,
    pub cost: Cost,
    /// Width and height in tiles.
    pub size: [u32; 2],
    pub sight: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub supply_provided: f64,
    /// Resources workers can drop off here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropoff: Vec<Resource>,
    /// The kind of resource node it must be built on, if any. Such a building is gathered
    /// inside: by every worker of its side that gathers that resource inside
    /// (`Ability::Gather::inside`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_node: Option<Resource>,
    /// For buildings on nodes: how fast gathering goes here (1 is normal).
    #[serde(default = "one_f", skip_serializing_if = "is_one_f")]
    pub collection_speed: f64,
    #[serde(default = "land", skip_serializing_if = "is_land")]
    pub placement: Placement,
    #[serde(default, rename = "attack", skip_serializing_if = "Vec::is_empty")]
    pub attacks: Vec<Attack>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detection: bool,
    /// Units it trains.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trains: Vec<String>,
    /// How many units it trains at once.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub production_slots: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero_u")]
    pub start_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket: Option<Socket>,
    #[serde(default, rename = "research", skip_serializing_if = "Vec::is_empty")]
    pub research: Vec<Research>,
    /// Buildings it can become, by an upgrade researched in it. The upgrade
    /// costs what the new building costs and takes its build time; the new
    /// building keeps everything the old one could train and research, and
    /// counts as it for whatever requires it. (Henry, 2026-12-07: "buildings
    /// can become other buildings by researching an upgrade, and unlike
    /// units, they keep their old things they could build when they
    /// upgrade.") A building can be upgraded into from one building only,
    /// and has its size and placement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upgrades: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

fn land() -> Placement {
    Placement::Land
}

/// The shared rules: `data/rules.toml`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub ticks_per_second: u32,
    pub tile_px: u32,
    pub max_supply: f64,
    pub building_defenses: Defenses,
    pub building_seconds_per_hp: f64,
    pub starting_resources: Cost,
    pub cost_rule: CostRule,
}

/// Henry's cost rule: a unit's energy is the share of its total cost that pays for
/// its abilities.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CostRule {
    /// Percent of the total per ability, area attack or on-hit effect the unit has
    /// without research.
    pub percent_per_ability: u32,
    pub max_percent: u32,
    /// Energy is rounded to a multiple of this; halves round up.
    pub round_to: u32,
}

impl Faction {
    pub fn parse(text: &str) -> Result<Faction, toml::de::Error> {
        toml::from_str(text)
    }

    /// The faction as a file, as `parse` reads it.
    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("a faction always serializes")
    }

    pub fn unit(&self, id: &str) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id)
    }

    /// Whether a unit may stand still, with speed 0 and no movement: only a
    /// form that another unit changes into and back from and that isn't
    /// trained (a Siege Tank in Siege Mode, a burrowed Lurker). Everything else
    /// walks or flies (Henry, 2026-12-18: "walk or fly should always be
    /// selected, one or the other").
    pub fn may_stand_still(&self, id: &str) -> bool {
        let turns = |from: &Unit, to: &str| from.abilities.iter().any(|a| matches!(a, Ability::Transform { into, .. } if into.iter().any(|i| i == to)));
        let Some(u) = self.unit(id) else { return false };
        !self.buildings.iter().any(|b| b.trains.iter().any(|t| t == id)) && self.units.iter().any(|o| o.id != id && turns(o, id) && turns(u, &o.id))
    }

    /// Brings a team saved before that rule into it: a unit that neither walks
    /// nor flies, and can't stand still, walks; one slower than the least goes
    /// at the least, which keeps its points and the team's limits about as
    /// they were. Whether it changed anything.
    pub fn keep_units_moving(&mut self) -> bool {
        let still: Vec<bool> = self.units.iter().map(|u| self.may_stand_still(&u.id)).collect();
        let mut changed = false;
        for (u, still) in self.units.iter_mut().zip(still) {
            if !still && !u.movement.contains(&Movement::Walk) && !u.movement.contains(&Movement::Fly) {
                u.movement.insert(0, Movement::Walk);
                changed = true;
            }
            if !u.movement.is_empty() && u.speed < MIN_SPEED {
                u.speed = MIN_SPEED;
                changed = true;
            }
        }
        changed
    }

    pub fn building(&self, id: &str) -> Option<&Building> {
        self.buildings.iter().find(|b| b.id == id)
    }
}

impl Rules {
    pub fn parse(text: &str) -> Result<Rules, toml::de::Error> {
        toml::from_str(text)
    }
}

/// The shared rules, built into the program.
pub const RULES_TOML: &str = include_str!("../../../data/rules.toml");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_factions::{TERRAN_TOML, ZERG_TOML};

    #[test]
    fn factions_save_and_read_back_the_same() {
        for text in [TERRAN_TOML, ZERG_TOML] {
            let f = Faction::parse(text).unwrap();
            let saved = f.to_toml();
            let back = Faction::parse(&saved).unwrap_or_else(|e| panic!("{e}\n{saved}"));
            assert_eq!(format!("{f:?}"), format!("{back:?}"));
            assert_eq!(saved, back.to_toml());
        }
    }
}
