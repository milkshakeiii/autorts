//! The rules of **free design**, one of the game's four modes (the client's `mode.rs` lists
//! them), with `points` for what a team costs. The other two that design on the same screen,
//! the socket mode and the campaign, use what's here within their sockets.
//!
//! Changing a faction on the army-building screen: the minimal kit a new faction
//! starts with, adding and removing units, buildings and research, and the wires
//! between them.
//!
//! Wires are kept in the data the way the data files write them (a building's
//! `trains`, a unit's `requires`, a Build ability's `buildings` and so on); this
//! module lists them as wires and makes or breaks them.

use std::collections::BTreeMap;

use crate::data::{Ability, BuildMode, Cost, Faction, Research, ResearchEffect, Stat, Unit};
use crate::points::Tree;

/// The faction a new design starts from (Henry, 2026-12-06): one main building
/// that's a drop-off, trains a worker and starts in play, and one worker that
/// gathers and builds, with plain stats.
pub const MINIMAL_KIT: &str = r#"
[faction]
name = "New faction"
layout = { base = [8, 8], worker = [152, 8] }

[[unit]]
id = "worker"
name = "Worker"
health = 40
defenses = { melee = 0, ranged = 0, special = 0 }
speed = 3.0
movement = ["walk"]
sight = 7
sprite = "beetle1"
supply = 1
cost = { matter = 60 }
build_time = 12
start_count = 4

[[unit.attack]]
type = "melee"
damage = 5
cooldown = 1
range = 0.5
targets = "ground"

[[unit.ability]]
kind = "build"
name = "Build"
mode = "stays"
buildings = ["base"]

[[unit.ability]]
kind = "gather"
name = "Gather matter"
resource = "matter"
sharing = "one_per_node"
deposit = "carry_back"
amount = 8
time = 3

[[unit.ability]]
kind = "gather"
name = "Gather energy"
resource = "energy"
sharing = "multiples_ok"
max_per_node = 3
deposit = "instant"
rate = 1.2

[[building]]
id = "base"
name = "Base"
hp = 1500
cost = { matter = 400 }
size = [4, 3]
sight = 10
supply_provided = 10
dropoff = ["matter", "energy"]
trains = ["worker"]
start_count = 1
"#;

pub fn minimal_kit() -> Faction {
    Faction::parse(MINIMAL_KIT).expect("the minimal kit parses")
}

/// One end of a wire: a unit's or building's rectangle, or a research line inside
/// a building.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Node {
    Unit(String),
    Building(String),
    Research(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WireKind {
    /// A building trains a unit.
    Trains,
    /// A building must exist first, for a building, unit or research.
    Requires,
    /// A worker builds a building.
    Builds,
    /// A unit turns into another.
    TurnsInto,
    /// An ability summons units.
    Summons,
    /// A research raises a unit's stats.
    Improves,
    /// A research unlocks one of a unit's abilities.
    Unlocks,
    /// A building can be upgraded into another.
    UpgradesInto,
}

impl WireKind {
    pub fn label(self) -> &'static str {
        match self {
            WireKind::Trains => "TRAINS",
            WireKind::Requires => "REQUIRED FIRST",
            WireKind::Builds => "BUILDS",
            WireKind::TurnsInto => "TURNS INTO",
            WireKind::Summons => "SUMMONS",
            WireKind::Improves => "IMPROVES",
            WireKind::Unlocks => "UNLOCKS",
            WireKind::UpgradesInto => "UPGRADES INTO",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Wire {
    pub kind: WireKind,
    pub from: Node,
    pub to: Node,
}

fn wire(kind: WireKind, from: Node, to: Node) -> Wire {
    Wire { kind, from, to }
}

/// Every wire in the faction.
pub fn wires(f: &Faction) -> Vec<Wire> {
    use Node::*;
    let mut out = Vec::new();
    for b in &f.buildings {
        for u in &b.trains {
            out.push(wire(WireKind::Trains, Building(b.id.clone()), Unit(u.clone())));
        }
        for r in &b.requires {
            out.push(wire(WireKind::Requires, Building(r.clone()), Building(b.id.clone())));
        }
        for u in &b.upgrades {
            out.push(wire(WireKind::UpgradesInto, Building(b.id.clone()), Building(u.clone())));
        }
        for res in &b.research {
            for r in &res.requires {
                out.push(wire(WireKind::Requires, Building(r.clone()), Research(res.id.clone())));
            }
            let mut improved: Vec<&String> = res.effects.iter().flat_map(|e| &e.units).collect();
            improved.sort();
            improved.dedup();
            for u in improved {
                out.push(wire(WireKind::Improves, Research(res.id.clone()), Unit(u.clone())));
            }
        }
    }
    for u in &f.units {
        for r in &u.requires {
            out.push(wire(WireKind::Requires, Building(r.clone()), Unit(u.id.clone())));
        }
        let mut unlocks = Vec::new();
        for a in &u.abilities {
            if let Some(r) = a.research()
                && !unlocks.contains(&r)
            {
                unlocks.push(r);
                out.push(wire(WireKind::Unlocks, Research(r.to_string()), Unit(u.id.clone())));
            }
            match a {
                Ability::Build { buildings, .. } => {
                    for b in buildings {
                        out.push(wire(WireKind::Builds, Unit(u.id.clone()), Building(b.clone())));
                    }
                }
                Ability::Transform { into, .. } => {
                    for t in into {
                        out.push(wire(WireKind::TurnsInto, Unit(u.id.clone()), Unit(t.clone())));
                    }
                }
                Ability::Deathtouch { summons: Some(s), .. } => out.push(wire(WireKind::Summons, Unit(u.id.clone()), Unit(s.unit.clone()))),
                _ => {}
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn research_mut<'a>(f: &'a mut Faction, rid: &str) -> Option<&'a mut Research> {
    f.buildings.iter_mut().flat_map(|b| b.research.iter_mut()).find(|r| r.id == rid)
}

fn research<'a>(f: &'a Faction, rid: &str) -> Option<&'a Research> {
    f.buildings.iter().flat_map(|b| b.research.iter()).find(|r| r.id == rid)
}

/// Whether building `a` needs building `b`, directly or further back.
fn needs(f: &Faction, a: &str, b: &str) -> bool {
    Tree::new(f).closure([a]).contains(b)
}

fn name_of(f: &Faction, n: &Node) -> String {
    match n {
        Node::Unit(id) => f.unit(id).map_or(id.clone(), |u| u.name.clone()),
        Node::Building(id) => f.building(id).map_or(id.clone(), |b| b.name.clone()),
        Node::Research(id) => research(f, id).map_or(id.clone(), |r| r.name.clone()),
    }
}

/// Makes a wire from one rectangle (or research line) to another. What it means
/// comes from what's at each end. Returns the kind of wire made, or why none was.
pub fn connect(f: &mut Faction, from: &Node, to: &Node) -> Result<WireKind, String> {
    use Node::*;
    let (a, b) = (name_of(f, from), name_of(f, to));
    let already = || Err(format!("{a} is already wired to {b}"));
    match (from, to) {
        (Building(bid), Unit(uid)) => {
            let bld = f.buildings.iter_mut().find(|x| x.id == *bid).ok_or("no such building")?;
            if bld.trains.contains(uid) {
                return already();
            }
            bld.trains.push(uid.clone());
            Ok(WireKind::Trains)
        }
        (Unit(uid), Building(bid)) => {
            let u = f.units.iter_mut().find(|x| x.id == *uid).ok_or("no such unit")?;
            for ab in &mut u.abilities {
                if let Ability::Build { buildings, .. } = ab {
                    if buildings.contains(bid) {
                        return already();
                    }
                    buildings.push(bid.clone());
                    return Ok(WireKind::Builds);
                }
            }
            u.abilities.push(Ability::Build { name: "Build".into(), mode: BuildMode::Stays, buildings: vec![bid.clone()], research: None });
            Ok(WireKind::Builds)
        }
        (Building(x), Building(y)) => {
            if x == y {
                return Err("a building can't require itself".into());
            }
            if needs(f, x, y) {
                return Err(format!("{a} already needs {b}: that would go round in a circle"));
            }
            let bld = f.buildings.iter_mut().find(|z| z.id == *y).ok_or("no such building")?;
            if bld.requires.contains(x) {
                return already();
            }
            bld.requires.push(x.clone());
            Ok(WireKind::Requires)
        }
        (Unit(x), Unit(y)) => {
            if x == y {
                return Err("a unit can't turn into itself".into());
            }
            let u = f.units.iter_mut().find(|z| z.id == *x).ok_or("no such unit")?;
            for ab in &mut u.abilities {
                if let Ability::Transform { into, .. } = ab {
                    if into.contains(y) {
                        return already();
                    }
                    into.push(y.clone());
                    return Ok(WireKind::TurnsInto);
                }
            }
            u.abilities.push(Ability::Transform { name: format!("Turn into {b}"), into: vec![y.clone()], cooldown: 1.0, research: None });
            Ok(WireKind::TurnsInto)
        }
        (Research(rid), Unit(uid)) => {
            let r = research_mut(f, rid).ok_or("no such research")?;
            if r.effects.iter().any(|e| e.units.contains(uid)) {
                return already();
            }
            if r.effects.is_empty() {
                r.effects.push(ResearchEffect { units: Vec::new(), stat: Stat::Damage, add: 1.0 });
            }
            for e in &mut r.effects {
                e.units.push(uid.clone());
            }
            Ok(WireKind::Improves)
        }
        (Building(bid), Research(rid)) => {
            let r = research_mut(f, rid).ok_or("no such research")?;
            if r.requires.contains(bid) {
                return already();
            }
            r.requires.push(bid.clone());
            Ok(WireKind::Requires)
        }
        _ => Err(format!("{a} can't be wired to {b}")),
    }
}

/// Removes a wire.
pub fn disconnect(f: &mut Faction, w: &Wire) {
    use Node::*;
    match (&w.kind, &w.from, &w.to) {
        (WireKind::Trains, Building(b), Unit(u)) => {
            if let Some(b) = f.buildings.iter_mut().find(|x| x.id == *b) {
                b.trains.retain(|x| x != u);
            }
        }
        (WireKind::Requires, Building(r), Building(b)) => {
            if let Some(b) = f.buildings.iter_mut().find(|x| x.id == *b) {
                b.requires.retain(|x| x != r);
            }
        }
        (WireKind::Requires, Building(r), Unit(u)) => {
            if let Some(u) = f.units.iter_mut().find(|x| x.id == *u) {
                u.requires.retain(|x| x != r);
            }
        }
        (WireKind::UpgradesInto, Building(a), Building(b)) => {
            if let Some(a) = f.buildings.iter_mut().find(|x| x.id == *a) {
                a.upgrades.retain(|x| x != b);
            }
        }
        (WireKind::Requires, Building(b), Research(rid)) => {
            if let Some(r) = research_mut(f, rid) {
                r.requires.retain(|x| x != b);
            }
        }
        (WireKind::Improves, Research(rid), Unit(u)) => {
            if let Some(r) = research_mut(f, rid) {
                for e in &mut r.effects {
                    e.units.retain(|x| x != u);
                }
            }
        }
        (WireKind::Unlocks, Research(rid), Unit(u)) => {
            if let Some(u) = f.units.iter_mut().find(|x| x.id == *u) {
                for a in &mut u.abilities {
                    clear_research(a, rid);
                }
            }
        }
        (WireKind::Builds, Unit(u), Building(b)) => {
            if let Some(u) = f.units.iter_mut().find(|x| x.id == *u) {
                for a in &mut u.abilities {
                    if let Ability::Build { buildings, .. } = a {
                        buildings.retain(|x| x != b);
                    }
                }
                u.abilities.retain(|a| !matches!(a, Ability::Build { buildings, .. } if buildings.is_empty()));
            }
        }
        (WireKind::TurnsInto, Unit(u), Unit(t)) => {
            if let Some(u) = f.units.iter_mut().find(|x| x.id == *u) {
                for a in &mut u.abilities {
                    if let Ability::Transform { into, .. } = a {
                        into.retain(|x| x != t);
                    }
                }
                u.abilities.retain(|a| !matches!(a, Ability::Transform { into, .. } if into.is_empty()));
            }
        }
        (WireKind::Summons, Unit(u), Unit(_)) => {
            if let Some(u) = f.units.iter_mut().find(|x| x.id == *u) {
                for a in &mut u.abilities {
                    if let Ability::Deathtouch { summons, .. } = a {
                        *summons = None;
                    }
                }
            }
        }
        _ => {}
    }
}

/// Switches a building → unit wire between "trains" and "required first", and a
/// building → building wire between "required first" and "upgrades into"
/// (when the second building isn't upgraded from another already). Returns the
/// new kind, or `None` if this wire has no other meaning.
pub fn switch(f: &mut Faction, w: &Wire) -> Option<WireKind> {
    if let (Node::Building(a), Node::Building(b)) = (&w.from, &w.to) {
        match w.kind {
            WireKind::Requires => {
                if upgraded_from(f, b).is_some() || upgrade_line(f, a).contains(&b.as_str()) {
                    return None;
                }
                disconnect(f, w);
                f.buildings.iter_mut().find(|x| x.id == *a)?.upgrades.push(b.clone());
                tidy_upgrades(f);
                return Some(WireKind::UpgradesInto);
            }
            WireKind::UpgradesInto => {
                disconnect(f, w);
                f.buildings.iter_mut().find(|x| x.id == *b)?.requires.push(a.clone());
                return Some(WireKind::Requires);
            }
            _ => return None,
        }
    }
    let (Node::Building(b), Node::Unit(u)) = (&w.from, &w.to) else { return None };
    let next = match w.kind {
        WireKind::Trains => WireKind::Requires,
        WireKind::Requires => WireKind::Trains,
        _ => return None,
    };
    disconnect(f, w);
    match next {
        WireKind::Requires => f.units.iter_mut().find(|x| x.id == *u)?.requires.push(b.clone()),
        _ => f.buildings.iter_mut().find(|x| x.id == *b)?.trains.push(u.clone()),
    }
    Some(next)
}

fn clear_research(a: &mut Ability, rid: &str) {
    let r = match a {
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
        | Ability::Transform { research, .. } => research,
    };
    if r.as_deref() == Some(rid) {
        *r = None;
    }
}

/// An id not yet used by any unit, building or research: `base`, or `base_2`,
/// `base_3` and so on.
pub fn unique_id(f: &Faction, base: &str) -> String {
    let taken = |id: &str| f.unit(id).is_some() || f.building(id).is_some() || research(f, id).is_some();
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base}_{n}")).find(|id| !taken(id)).expect("some id is free")
}

/// Adds a unit with plain stats. Returns its id.
pub fn new_unit(f: &mut Faction) -> String {
    let id = unique_id(f, "unit");
    let n = f.units.len() + 1;
    let text = format!(
        r#"
id = "{id}"
name = "Unit {n}"
health = 50
defenses = {{ melee = 0, ranged = 0, special = 0 }}
speed = 3.0
movement = ["walk"]
sight = 7
sprite = "beetle1"
supply = 1
cost = {{ matter = 50 }}
build_time = 15

[[attack]]
type = "ranged"
damage = 6
cooldown = 1
range = 4
targets = "ground"
"#
    );
    f.units.push(toml::from_str::<Unit>(&text).expect("a plain unit parses"));
    id
}

/// Adds a building with plain stats. Returns its id.
pub fn new_building(f: &mut Faction) -> String {
    let id = unique_id(f, "building");
    let n = f.buildings.len() + 1;
    let text = format!(
        r#"
id = "{id}"
name = "Building {n}"
hp = 1000
cost = {{ matter = 150 }}
size = [3, 3]
sight = 8
"#
    );
    f.buildings.push(toml::from_str(&text).expect("a plain building parses"));
    id
}

/// The building this one is upgraded from, if any.
pub fn upgraded_from<'a>(f: &'a Faction, building: &str) -> Option<&'a str> {
    f.buildings.iter().find(|b| b.upgrades.iter().any(|u| u == building)).map(|b| b.id.as_str())
}

/// A building and every building it's upgraded from, down the line, oldest
/// last.
pub fn upgrade_line<'a>(f: &'a Faction, building: &'a str) -> Vec<&'a str> {
    let mut v = vec![building];
    while let Some(p) = upgraded_from(f, v.last().unwrap()) {
        if v.contains(&p) {
            break;
        }
        v.push(p);
    }
    v
}

/// Every melee attack reaching as far as melee does (Henry, 2026-12-09), as a
/// faction saved before that opens. Returns how many changed.
pub fn fix_melee_ranges(f: &mut Faction) -> usize {
    let attacks = f.units.iter_mut().flat_map(|u| u.attacks.iter_mut()).chain(f.buildings.iter_mut().flat_map(|b| b.attacks.iter_mut()));
    let mut n = 0;
    for a in attacks.filter(|a| a.kind == crate::data::AttackType::Melee && a.range != crate::data::MELEE_RANGE) {
        a.range = crate::data::MELEE_RANGE;
        a.min_range = 0.0;
        n += 1;
    }
    n
}

/// Keeps upgrades sound: a building is upgraded from one building at most, not
/// from itself or round in a circle, and has that building's size and
/// placement.
pub fn tidy_upgrades(f: &mut Faction) {
    let mut seen: Vec<String> = Vec::new();
    for i in 0..f.buildings.len() {
        let me = f.buildings[i].id.clone();
        let ups = std::mem::take(&mut f.buildings[i].upgrades);
        let mut keep = Vec::new();
        for u in ups {
            let circle = upgrade_line(f, &me).contains(&u.as_str());
            if u != me && !seen.contains(&u) && !circle && f.building(&u).is_some() {
                seen.push(u.clone());
                keep.push(u);
            }
        }
        f.buildings[i].upgrades = keep;
    }
    for i in 0..f.buildings.len() {
        let Some(p) = upgraded_from(f, &f.buildings[i].id).map(str::to_string) else { continue };
        let Some(src) = f.building(&p) else { continue };
        let (size, placement, on_node) = (src.size, src.placement, src.on_node);
        let b = &mut f.buildings[i];
        b.size = size;
        b.placement = placement;
        b.on_node = on_node;
    }
}

/// Adds a building that this one upgrades into: a copy of it with a quarter
/// more health, training and researching nothing of its own yet (it keeps
/// what this one does). Returns its id.
pub fn add_upgrade(f: &mut Faction, building: &str) -> Option<String> {
    let src = f.building(building)?.clone();
    let id = unique_id(f, &format!("{}_upgraded", src.id));
    let mut b = src.clone();
    b.id = id.clone();
    b.name = format!("{} II", src.name);
    b.hp = (src.hp * 1.25).round();
    b.trains = Vec::new();
    b.research = Vec::new();
    b.requires = Vec::new();
    b.upgrades = Vec::new();
    b.start_count = 0;
    b.note = None;
    f.buildings.push(b);
    f.buildings.iter_mut().find(|x| x.id == building)?.upgrades.push(id.clone());
    Some(id)
}

/// Adds a research line to a building. Returns its id.
pub fn new_research(f: &mut Faction, building: &str) -> Option<String> {
    let id = unique_id(f, "research");
    let n = f.buildings.iter().map(|b| b.research.len()).sum::<usize>() + 1;
    let b = f.buildings.iter_mut().find(|b| b.id == building)?;
    b.research.push(Research {
        id: id.clone(),
        name: format!("Research {n}"),
        cost: Cost { matter: 100, energy: 100 },
        time: 60.0,
        levels: 1,
        cost_per_level: Cost::default(),
        requires: Vec::new(),
        effects: Vec::new(),
        socket: None,
    });
    Some(id)
}

/// The abilities that can be added from the side panel, as their data kind and
/// the name shown. Transforms and building are made with wires. (Lifelink and a paid attack
/// are both an enhanced attack, and an aura is a buff: two ways to start on the same thing.)
pub const ABILITY_KINDS: [(&str, &str); 18] = [
    ("gather", "GATHER"),
    ("detection", "DETECTION"),
    ("invisibility", "INVISIBILITY"),
    ("stim", "STIM"),
    ("heal", "HEAL"),
    ("lockdown", "LOCKDOWN"),
    ("defensive_matrix", "DEFENSIVE MATRIX"),
    ("emp", "EMP"),
    ("poison_cloud", "POISON CLOUD"),
    ("slow_cloud", "SLOW CLOUD"),
    ("spell_attack", "SPELL ATTACK"),
    ("deathtouch", "DEATHTOUCH"),
    ("lifelink", "LIFELINK"),
    ("paid_attack", "PAID ATTACK"),
    ("blink", "BLINK"),
    ("mana_burn", "MANA BURN"),
    ("buff", "BUFF"),
    ("aura", "AURA"),
];

/// A new ability of a kind, with numbers taken from the Brood War factions.
pub fn default_ability(kind: &str) -> Option<Ability> {
    let text = match kind {
        "gather" => r#"kind = "gather"
name = "Gather matter"
resource = "matter"
sharing = "one_per_node"
deposit = "carry_back"
amount = 8
time = 3"#,
        "detection" => r#"kind = "detection"
name = "Detection""#,
        "invisibility" => r#"kind = "invisibility"
name = "Cloak"
mana_cost = 25
duration = 30
cooldown = 10"#,
        "stim" => r#"kind = "stim"
name = "Stim"
health_cost = 10
attack_speed_percent = 50
move_speed_percent = 50
duration = 10
cooldown = 10"#,
        "heal" => r#"kind = "heal"
name = "Heal"
health_per_mana = 2
amount = 6
cooldown = 0.5
range = 1"#,
        "lockdown" => r#"kind = "lockdown"
name = "Lockdown"
mana_cost = 100
range = 8
duration = 40
condition = "big"
cooldown = 10"#,
        "defensive_matrix" => r#"kind = "defensive_matrix"
name = "Defensive Matrix"
mana_cost = 100
range = 10
absorbs = 250
duration = 40
cooldown = 5"#,
        "emp" => r#"kind = "emp"
name = "EMP"
mana_cost = 100
range = 8
radius = 2
cooldown = 10"#,
        "poison_cloud" => r#"kind = "poison_cloud"
name = "Poison Cloud"
mana_cost = 75
range = 9
radius = 1
damage = 250
duration = 23
can_kill = true
cooldown = 5"#,
        "slow_cloud" => r#"kind = "slow_cloud"
name = "Slow Cloud"
mana_cost = 75
range = 9
radius = 2
move_percent = 50
attack_percent = 50
duration = 20
cooldown = 5"#,
        "spell_attack" => r#"kind = "spell_attack"
name = "Spell Attack"
mana_cost = 150
range = 10
damage = 260
attack_type = "special"
cooldown = 10"#,
        "deathtouch" => r#"kind = "deathtouch"
name = "Deathtouch"
mana_cost = 150
range = 9
percent = 50
targets = "ground"
cooldown = 10"#,
        "lifelink" => r#"kind = "enhanced_attack"
name = "Lifelink"
effects = [{ kind = "lifelink", percent = 30 }]"#,
        "paid_attack" => r#"kind = "enhanced_attack"
name = "Paid Attack"
mana_cost = 5
damage_percent = 40"#,
        "blink" => r#"kind = "blink"
name = "Blink"
mana_cost = 50
range = 4
cooldown = 5"#,
        "mana_burn" => r#"kind = "mana_burn"
name = "Mana Burn"
mana_cost = 50
range = 5
amount = 40
cooldown = 5"#,
        "buff" => r#"kind = "buff"
name = "Buff"
on = "ally"
raises = { attack_speed_percent = 40 }
mana_cost = 50
range = 5
duration = 10
cooldown = 1"#,
        "aura" => r#"kind = "buff"
name = "Aura"
on = "aura"
raises = { damage_percent = 10 }
radius = 3"#,
        _ => return None,
    };
    toml::from_str(text).ok()
}

/// Gives a unit an ability. Spells need mana, so a unit without any gets some.
pub fn add_ability(f: &mut Faction, unit: &str, kind: &str) -> Option<()> {
    let a = default_ability(kind)?;
    let u = f.units.iter_mut().find(|u| u.id == unit)?;
    if (a.mana_cost() > 0.0 || matches!(a, Ability::Heal { .. })) && u.mana.is_none() {
        u.mana = Some(crate::data::Mana { start: 50.0, max: 200.0, regen: 0.56 });
    }
    // Enough mana to cast it.
    if let Some(m) = &mut u.mana {
        m.max = m.max.max(a.mana_cost());
    }
    u.abilities.push(a);
    Some(())
}

/// Removes a unit, building or research, and every wire to it.
pub fn remove(f: &mut Faction, n: &Node) {
    match n {
        Node::Unit(id) => {
            for w in wires(f).into_iter().filter(|w| w.from == *n || w.to == *n) {
                disconnect(f, &w);
            }
            f.units.retain(|u| u.id != *id);
            f.faction.layout.remove(id);
        }
        Node::Building(id) => {
            let research: Vec<String> = f.building(id).map(|b| b.research.iter().map(|r| r.id.clone()).collect()).unwrap_or_default();
            for r in &research {
                remove(f, &Node::Research(r.clone()));
            }
            for w in wires(f).into_iter().filter(|w| w.from == *n || w.to == *n) {
                disconnect(f, &w);
            }
            f.buildings.retain(|b| b.id != *id);
            f.faction.layout.remove(id);
        }
        Node::Research(id) => {
            for u in &mut f.units {
                for a in &mut u.abilities {
                    clear_research(a, id);
                }
            }
            for b in &mut f.buildings {
                b.research.retain(|r| r.id != *id);
            }
        }
    }
}

/// Columns by tech depth, buildings above units: where rectangles go when they
/// have no place yet. Places already given are kept.
pub fn place_missing(f: &mut Faction, col_w: i32, row_h: impl Fn(&Node) -> i32) {
    let tree = Tree::new(f);
    let mut col: BTreeMap<u32, i32> = BTreeMap::new();
    // Columns start below what's already placed in them.
    let mut todo = Vec::new();
    for b in &f.buildings {
        todo.push((tree.building_depth(&b.id), Node::Building(b.id.clone())));
    }
    // A unit nothing trains (a form, or summoned) goes a column past the unit it
    // comes from.
    let made: std::collections::BTreeSet<&str> = f.buildings.iter().flat_map(|b| b.trains.iter().map(String::as_str)).collect();
    let all_wires = wires(f);
    let column = |id: &str| -> u32 {
        let mut at = id.to_string();
        let mut extra = 0;
        for _ in 0..8 {
            if made.contains(at.as_str()) || tree.comes_from.contains_key(at.as_str()) {
                break;
            }
            let Some(src) = all_wires.iter().find(|w| matches!(w.kind, WireKind::TurnsInto | WireKind::Summons) && w.to == Node::Unit(at.clone())).map(|w| node_id(&w.from).to_string()) else { break };
            at = src;
            extra += 1;
        }
        tree.unit_depth(&at) + extra
    };
    for u in &f.units {
        todo.push((column(&u.id), Node::Unit(u.id.clone())));
    }
    // (By where each one is, not its depth: it may have been moved.)
    for (_, n) in &todo {
        let id = node_id(n);
        if let Some(&[x, y]) = f.faction.layout.get(id) {
            let e = col.entry(((x - 8).max(0) / col_w.max(1)) as u32).or_insert(0);
            *e = (*e).max(y + row_h(n) + 8);
        }
    }
    let mut placed = Vec::new();
    for (d, n) in todo {
        let id = node_id(&n).to_string();
        if f.faction.layout.contains_key(&id) {
            continue;
        }
        let y = col.entry(d).or_insert(8);
        placed.push((id, [8 + d as i32 * col_w, *y]));
        *y += row_h(&n) + 8;
    }
    drop(tree);
    f.faction.layout.extend(placed);
}

pub fn node_id(n: &Node) -> &str {
    match n {
        Node::Unit(id) | Node::Building(id) | Node::Research(id) => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{Kind, check_faction};
    use crate::data::{RULES_TOML, Rules};
    use crate::test_factions::TERRAN_TOML;

    fn problems(f: &Faction) -> Vec<String> {
        check_faction(f, &Rules::parse(RULES_TOML).unwrap()).into_iter().filter(|p| p.kind != Kind::CostRule).map(|p| p.to_string()).collect()
    }

    #[test]
    fn the_minimal_kit_is_sound() {
        assert_eq!(problems(&minimal_kit()), Vec::<String>::new());
    }

    #[test]
    fn wires_follow_what_is_at_each_end() {
        let mut f = minimal_kit();
        let barracks = new_building(&mut f);
        let soldier = new_unit(&mut f);
        assert_eq!(connect(&mut f, &Node::Building("base".into()), &Node::Building(barracks.clone())), Ok(WireKind::Requires));
        assert_eq!(connect(&mut f, &Node::Unit("worker".into()), &Node::Building(barracks.clone())), Ok(WireKind::Builds));
        assert_eq!(connect(&mut f, &Node::Building(barracks.clone()), &Node::Unit(soldier.clone())), Ok(WireKind::Trains));
        assert!(connect(&mut f, &Node::Building(barracks.clone()), &Node::Building("base".into())).is_err(), "a loop");
        assert_eq!(problems(&f), Vec::<String>::new());
        let rid = new_research(&mut f, &barracks).unwrap();
        assert_eq!(connect(&mut f, &Node::Research(rid.clone()), &Node::Unit(soldier.clone())), Ok(WireKind::Improves));
        assert_eq!(problems(&f), Vec::<String>::new());
        // Trains ↔ required first.
        let w = wire(WireKind::Trains, Node::Building(barracks.clone()), Node::Unit(soldier.clone()));
        assert_eq!(switch(&mut f, &w), Some(WireKind::Requires));
        assert!(f.unit(&soldier).unwrap().requires.contains(&barracks));
        assert!(!f.building(&barracks).unwrap().trains.contains(&soldier));
        // Removing the barracks takes its research and wires with it.
        remove(&mut f, &Node::Building(barracks.clone()));
        assert!(wires(&f).iter().all(|w| w.from != Node::Building(barracks.clone()) && w.to != Node::Building(barracks.clone())));
        assert!(f.unit(&soldier).unwrap().requires.is_empty());
        assert_eq!(problems(&f).len(), 1, "only: nothing makes the soldier now: {:?}", problems(&f));
    }

    #[test]
    fn terran_has_the_wires_the_data_files_describe() {
        let f = Faction::parse(TERRAN_TOML).unwrap();
        let w = wires(&f);
        let has = |k, a: Node, b: Node| w.contains(&wire(k, a, b));
        assert!(has(WireKind::Trains, Node::Building("barracks".into()), Node::Unit("marine".into())));
        assert!(has(WireKind::Builds, Node::Unit("scv".into()), Node::Building("factory".into())));
        assert!(has(WireKind::TurnsInto, Node::Unit("siege_tank".into()), Node::Unit("siege_tank_sieged".into())));
        assert!(has(WireKind::Improves, Node::Research("u238_shells".into()), Node::Unit("marine".into())));
        assert!(has(WireKind::Unlocks, Node::Research("lockdown".into()), Node::Unit("ghost".into())));
    }

    #[test]
    fn every_ability_kind_can_be_added() {
        let mut f = minimal_kit();
        let u = new_unit(&mut f);
        for (kind, _) in ABILITY_KINDS {
            add_ability(&mut f, &u, kind).unwrap_or_else(|| panic!("{kind}"));
        }
        let saved = f.to_toml();
        Faction::parse(&saved).unwrap();
    }

    /// Henry, 2026-12-07: "buildings can become other buildings by researching
    /// an upgrade". On the screen: a button makes one, and a "required first"
    /// wire between buildings switches to "upgrades into" and back.
    #[test]
    fn upgrades_are_made_and_kept_sound() {
        let mut f = minimal_kit();
        let keep = add_upgrade(&mut f, "base").unwrap();
        assert_eq!(keep, "base_upgraded");
        let k = f.building(&keep).unwrap();
        assert_eq!((k.name.as_str(), k.hp, k.size, k.start_count), ("Base II", 1875.0, [4, 3], 0));
        assert!(k.trains.is_empty(), "it keeps the Base's, without listing them");
        assert!(wires(&f).contains(&wire(WireKind::UpgradesInto, Node::Building("base".into()), Node::Building(keep.clone()))));
        assert_eq!(problems(&f), Vec::<String>::new());
        assert_eq!(upgrade_line(&f, &keep), [keep.as_str(), "base"]);
        // Its size follows the Base's.
        f.buildings[0].size = [5, 5];
        tidy_upgrades(&mut f);
        assert_eq!(f.building(&keep).unwrap().size, [5, 5]);
        // A building that requires the Keep can be switched to an upgrade of it,
        // and back; but a building upgraded from one already can't be from two.
        let castle = new_building(&mut f);
        connect(&mut f, &Node::Building(keep.clone()), &Node::Building(castle.clone())).unwrap();
        let w = wire(WireKind::Requires, Node::Building(keep.clone()), Node::Building(castle.clone()));
        assert_eq!(switch(&mut f, &w), Some(WireKind::UpgradesInto));
        assert_eq!(upgrade_line(&f, &castle), [castle.as_str(), keep.as_str(), "base"]);
        assert_eq!(f.building(&castle).unwrap().size, [5, 5]);
        assert_eq!(problems(&f), Vec::<String>::new());
        let tower = new_building(&mut f);
        connect(&mut f, &Node::Building("base".into()), &Node::Building(castle.clone())).unwrap();
        assert_eq!(switch(&mut f, &wire(WireKind::Requires, Node::Building("base".into()), Node::Building(castle.clone()))), None, "the castle comes from the keep");
        connect(&mut f, &Node::Building(castle.clone()), &Node::Building(tower.clone())).unwrap();
        let back = wire(WireKind::UpgradesInto, Node::Building(keep.clone()), Node::Building(castle.clone()));
        assert_eq!(switch(&mut f, &back), Some(WireKind::Requires));
        assert!(f.building(&castle).unwrap().requires.contains(&keep));
        // Taking the Keep away takes its wires; the Base upgrades into nothing.
        remove(&mut f, &Node::Building(keep.clone()));
        assert!(f.building("base").unwrap().upgrades.is_empty());
        // Points: an upgrade counts for what it adds, one step deeper.
        let mut g = minimal_kit();
        let k2 = add_upgrade(&mut g, "base").unwrap();
        let rules = Rules::parse(RULES_TOML).unwrap();
        let levers = crate::points::Levers::parse(crate::points::POINTS_TOML).unwrap();
        let rep = crate::points::report(&levers, &g, &rules);
        let item = |id: &str| rep.items.iter().find(|i| i.id == id).unwrap().clone();
        assert_eq!(item(&k2).depth, 1);
        let hp_points = levers.roles.building_hp * (1875.0 - 1500.0);
        assert!((item(&k2).raw - hp_points).abs() < 1e-6, "{} vs {hp_points}", item(&k2).raw);
    }
}
