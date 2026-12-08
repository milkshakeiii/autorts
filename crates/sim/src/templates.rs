//! Socket templates (Henry, 2026-12-07 and 08): "a pre-determined set of
//! rectangles, wires, and point maximums" taken from real RTS teams, which the
//! player fills in. A socket fixes whether it's a unit, a building or a
//! research line, its wires, how many start in play, and its point maximum;
//! everything else is the player's ("All but kind and wires").
//!
//! A template is a faction file whose items carry a [`Socket`]. Each starts
//! with plain contents: the plain unit or building of the army-building
//! screen, with only what the wires and the start need kept from the real team
//! (a worker's building and gathering, a main building's drop-off and supply,
//! a flier's flying), so it plays from the start. Research lines keep the real
//! team's effects, since what a research improves is a wire.
//!
//! `tools templates` makes the files in `data/templates/`: Brood War's Terran
//! and Zerg from `data/` (Zerg with Lair, Hive and Greater Spire as upgrades,
//! as in Brood War), and the others from hand-written outlines in
//! `data/templates/outlines/`.

use std::collections::BTreeMap;

use toml::Value;

use crate::data::{Ability, Attack, Building, Faction, Movement, Research, Rules, Socket, Stat, Targets, Unit};
use crate::edit;
use crate::points::{Kind, Levers, Report, report, snap_costs};

/// The templates, as made by `tools templates`.
pub const TEMPLATES: [&str; 4] = [
    include_str!("../../../data/templates/brood_war_terran.toml"),
    include_str!("../../../data/templates/brood_war_zerg.toml"),
    include_str!("../../../data/templates/brood_war_protoss.toml"),
    include_str!("../../../data/templates/warcraft_3_human.toml"),
];

/// The templates' names, in order.
pub fn names() -> Vec<String> {
    TEMPLATES.iter().map(|t| Faction::parse(t).map_or_else(|e| format!("broken template: {e}"), |f| f.faction.name)).collect()
}

pub fn template(i: usize) -> Option<Faction> {
    Faction::parse(TEMPLATES.get(i)?).ok()
}

/// An item's socket, by its node.
pub fn socket<'a>(f: &'a Faction, n: &edit::Node) -> Option<&'a Socket> {
    match n {
        edit::Node::Unit(id) => f.unit(id)?.socket.as_ref(),
        edit::Node::Building(id) => f.building(id)?.socket.as_ref(),
        edit::Node::Research(id) => f.buildings.iter().flat_map(|b| &b.research).find(|r| r.id == *id)?.socket.as_ref(),
    }
}

/// The items worth more than their socket's maximum: (kind, id, name,
/// points, maximum). A small slack allows for rounding.
pub fn over(f: &Faction, rep: &Report) -> Vec<(Kind, String, String, f64, f64)> {
    let mut out = Vec::new();
    let mut check = |kind: Kind, id: &str, s: &Option<Socket>| {
        if let (Some(max), Some(it)) = (s.as_ref().and_then(|s| s.max), rep.item(kind, id))
            && it.points > max + 0.01
        {
            out.push((kind, id.to_string(), it.name.clone(), it.points, max));
        }
    };
    for u in &f.units {
        check(Kind::Unit, &u.id, &u.socket);
    }
    for b in &f.buildings {
        check(Kind::Building, &b.id, &b.socket);
        for r in &b.research {
            check(Kind::Research, &r.id, &r.socket);
        }
    }
    out
}

/// Up to the next multiple of 5, and at least 5.
fn ceil5(x: f64) -> f64 {
    ((x / 5.0).ceil() * 5.0).max(5.0)
}

fn plain_unit() -> Unit {
    let mut f = edit::minimal_kit();
    let id = edit::new_unit(&mut f);
    f.units.into_iter().find(|u| u.id == id).expect("a plain unit")
}

fn plain_building() -> Building {
    let mut f = edit::minimal_kit();
    let id = edit::new_building(&mut f);
    f.buildings.into_iter().find(|b| b.id == id).expect("a plain building")
}

/// Whether an ability carries a wire: building, gathering at a building,
/// turning into another unit, summoning one, or waiting on a research.
fn carries_a_wire(a: &Ability) -> bool {
    a.research().is_some() || matches!(a, Ability::Build { .. } | Ability::Gather { .. } | Ability::Transform { .. } | Ability::Deathtouch { summons: Some(_), .. })
}

/// A real unit's socket contents: the plain unit, keeping its name, movement,
/// what it requires, what it gives (supply), how long it lives, how many start,
/// and the abilities that carry wires.
fn plain_from_unit(u: &Unit) -> Unit {
    let mut p = plain_unit();
    p.id = u.id.clone();
    p.name = u.name.clone();
    p.movement = u.movement.clone();
    if u.movement.is_empty() {
        p.speed = 0.0;
    }
    p.requires = u.requires.clone();
    p.supply_provided = u.supply_provided;
    p.lifetime = u.lifetime;
    p.start_count = u.start_count;
    p.abilities = u.abilities.iter().filter(|a| carries_a_wire(a)).cloned().collect();
    // (A caster keeps its mana, for the spells it keeps.)
    p.mana = u.mana;
    // A worker doesn't fight much, and a flier's shot hits both.
    if u.abilities.iter().any(|a| matches!(a, Ability::Gather { .. })) {
        p.attacks = vec![Attack { kind: crate::data::AttackType::Melee, damage: 5.0, cooldown: 1.0, range: 0.5, min_range: 0.0, targets: Targets::Ground, area: None, effects: Vec::new(), note: None }];
    }
    p
}

/// A real building's socket contents: the plain building, keeping its name,
/// size and place, what it requires, trains and upgrades into, its roles
/// (drop-off, supply, production, a resource node), how many start, and its
/// research lines as they are.
fn plain_from_building(b: &Building) -> Building {
    let mut p = plain_building();
    p.id = b.id.clone();
    p.name = b.name.clone();
    p.size = b.size;
    p.placement = b.placement;
    p.on_node = b.on_node;
    p.collection_speed = b.collection_speed;
    p.dropoff = b.dropoff.clone();
    p.supply_provided = b.supply_provided;
    p.production_slots = b.production_slots;
    p.trains = b.trains.clone();
    p.requires = b.requires.clone();
    p.upgrades = b.upgrades.clone();
    p.start_count = b.start_count;
    p.research = b.research.clone();
    p
}

fn num(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{x:.2}").trim_end_matches('0').to_string() }
}

fn names_of(f: &Faction, ids: &[String]) -> String {
    let n: Vec<String> = ids.iter().map(|id| f.unit(id).map(|u| u.name.clone()).or_else(|| f.building(id).map(|b| b.name.clone())).unwrap_or_else(|| id.clone())).collect();
    match n.len() {
        0 => String::new(),
        1 => n[0].clone(),
        _ => format!("{} and {}", n[..n.len() - 1].join(", "), n[n.len() - 1]),
    }
}

fn describe_attack(a: &Attack) -> String {
    let kind = match a.kind {
        crate::data::AttackType::Melee => "melee",
        crate::data::AttackType::Ranged => "ranged",
        crate::data::AttackType::Special => "special",
    };
    let hits = match a.targets {
        Targets::Ground => "ground",
        Targets::Air => "air",
        Targets::Both => "ground and air",
    };
    let reach = if a.range > 1.0 { format!(" at range {}", num(a.range)) } else { String::new() };
    let area = if a.area.is_some() { ", in an area" } else { "" };
    format!("{kind} {} every {}s{reach}, hits {hits}{area}", num(a.damage), num(a.cooldown))
}

/// What a real unit was, in a line: for the socket's `about`.
pub fn describe_unit(f: &Faction, u: &Unit, game: &str) -> String {
    let mut parts = Vec::new();
    let moves = if u.movement.contains(&Movement::Fly) {
        "flies"
    } else if u.movement.is_empty() {
        "can't move"
    } else {
        "walks"
    };
    parts.push(format!("{moves}, {} HP", num(u.health)));
    for a in &u.attacks {
        parts.push(describe_attack(a));
    }
    if u.attacks.is_empty() {
        parts.push("no attack".into());
    }
    if u.supply_provided > 0.0 {
        parts.push(format!("gives {} supply", num(u.supply_provided)));
    }
    let gathers: Vec<&str> = u
        .abilities
        .iter()
        .filter_map(|a| match a {
            Ability::Gather { resource, .. } => Some(match resource {
                crate::data::Resource::Matter => "matter",
                crate::data::Resource::Energy => "energy",
            }),
            _ => None,
        })
        .collect();
    if !gathers.is_empty() {
        parts.push(format!("gathers {}", gathers.join(" and ")));
    }
    let others: Vec<String> = u.abilities.iter().filter(|a| !matches!(a, Ability::Gather { .. } | Ability::Build { .. })).map(|a| a.name().to_string()).collect();
    if !others.is_empty() {
        parts.push(others.join(", "));
    }
    if u.start_count > 0 {
        parts.push(format!("{} at the start", u.start_count));
    }
    let _ = f;
    format!("{game}'s {}: {}.", u.name, parts.join("; "))
}

/// What a real building was, in a line.
pub fn describe_building(f: &Faction, b: &Building, game: &str) -> String {
    let mut parts = Vec::new();
    if !b.trains.is_empty() {
        parts.push(format!("trains {}", names_of(f, &b.trains)));
    }
    if !b.upgrades.is_empty() {
        parts.push(format!("upgrades into {}", names_of(f, &b.upgrades)));
    }
    if !b.dropoff.is_empty() {
        parts.push("resources are brought here".into());
    }
    if b.supply_provided > 0.0 {
        parts.push(format!("gives {} supply", num(b.supply_provided)));
    }
    if b.on_node.is_some() {
        parts.push("built on an energy node".into());
    }
    for a in &b.attacks {
        parts.push(describe_attack(a));
    }
    if b.detection {
        parts.push("detects".into());
    }
    if parts.is_empty() {
        parts.push("unlocks what requires it".into());
    }
    parts.push(format!("{} HP", num(b.hp)));
    format!("{game}'s {}: {}.", b.name, parts.join("; "))
}

fn stat_name(s: Stat) -> &'static str {
    match s {
        Stat::Damage => "damage",
        Stat::Range => "range",
        Stat::Defense => "defense",
        Stat::Speed => "speed",
        Stat::Sight => "sight",
        Stat::MaxMana => "maximum mana",
        Stat::AttackSpeedPercent => "% attack speed",
    }
}

/// What a real research line was, in a line.
pub fn describe_research(f: &Faction, r: &Research, game: &str) -> String {
    let mut parts: Vec<String> = r
        .effects
        .iter()
        .map(|e| {
            let add = if e.stat == Stat::Defense { format!("{}%", num(e.add)) } else { num(e.add) };
            format!("+{add} {} for {}", stat_name(e.stat), names_of(f, &e.units))
        })
        .collect();
    let unlocks: Vec<String> = f.units.iter().flat_map(|u| u.abilities.iter().filter(|a| a.research() == Some(r.id.as_str())).map(move |a| format!("{}'s {}", u.name, a.name()))).collect();
    if !unlocks.is_empty() {
        parts.push(format!("unlocks {}", unlocks.join(", ")));
    }
    if parts.is_empty() {
        parts.push("does nothing yet".into());
    }
    let levels = if r.levels > 1 { format!(" ({} levels)", r.levels) } else { String::new() };
    format!("{game}'s {}{levels}: {}.", r.name, parts.join("; "))
}

/// Brood War's Zerg, with Lair, Hive and Greater Spire as upgrades as they
/// are in Brood War (the Zerg faction in `data/` has them as buildings of
/// their own). An upgrade has the roles of what it comes from.
pub fn brood_war_zerg(zerg: &Faction) -> Faction {
    let mut f = zerg.clone();
    let lines = [("hatchery", "lair"), ("lair", "hive"), ("spire", "greater_spire")];
    for (from, to) in lines {
        let src = f.building(from).cloned().expect("Zerg has it");
        if let Some(b) = f.buildings.iter_mut().find(|b| b.id == from) {
            b.upgrades.push(to.into());
        }
        if let Some(b) = f.buildings.iter_mut().find(|b| b.id == to) {
            b.requires.retain(|r| r != from);
            b.dropoff = src.dropoff.clone();
            b.supply_provided = src.supply_provided;
            b.production_slots = src.production_slots;
            b.note = None;
        }
        for u in &mut f.units {
            for a in &mut u.abilities {
                if let Ability::Build { buildings, .. } = a {
                    buildings.retain(|b| b != to);
                }
            }
        }
    }
    // The Greater Spire still needs a Hive.
    edit::tidy_upgrades(&mut f);
    f
}

/// A template from a real faction: every item in a socket, with the real
/// item's points (up to a multiple of 5) as its maximum and a line about what
/// it was, and plain contents.
pub fn from_real(real: &Faction, name: &str, about: &str, game: &str, levers: &Levers, rules: &Rules) -> Faction {
    let rep = report(levers, real, rules);
    let max = |kind: Kind, id: &str| rep.item(kind, id).map(|i| ceil5(i.points));
    let mut f = real.clone();
    f.faction.name = name.into();
    f.faction.modeled_on = None;
    f.faction.template = Some(name.into());
    f.faction.template_about = Some(about.into());
    f.faction.layout.clear();
    f.units = real
        .units
        .iter()
        .map(|u| {
            let mut p = plain_from_unit(u);
            p.socket = Some(Socket { max: max(Kind::Unit, &u.id), about: describe_unit(real, u, game) });
            p
        })
        .collect();
    f.buildings = real
        .buildings
        .iter()
        .map(|b| {
            let mut p = plain_from_building(b);
            p.socket = Some(Socket { max: max(Kind::Building, &b.id), about: describe_building(real, b, game) });
            for r in &mut p.research {
                r.socket = Some(Socket { max: max(Kind::Research, &r.id), about: describe_research(real, r, game) });
            }
            p
        })
        .collect();
    f
}

/// A template from a hand-written outline: each unit, building and research
/// line gets the plain contents for whatever the outline doesn't say.
pub fn from_outline(text: &str) -> Result<Faction, String> {
    let mut v: Value = toml::from_str(text).map_err(|e| e.to_string())?;
    let plain = |x: Value| -> toml::Table { x.as_table().cloned().unwrap_or_default() };
    let pu = plain(Value::try_from(plain_unit()).map_err(|e| e.to_string())?);
    let pb = plain(Value::try_from(plain_building()).map_err(|e| e.to_string())?);
    let fill = |base: &toml::Table, t: &mut Value| {
        if let Some(t) = t.as_table_mut() {
            for (k, x) in base {
                if !t.contains_key(k) && k != "id" && k != "name" {
                    t.insert(k.clone(), x.clone());
                }
            }
        }
    };
    let root = v.as_table_mut().ok_or("not a table")?;
    if let Some(Value::Array(us)) = root.get_mut("unit") {
        for u in us {
            fill(&pu, u);
        }
    }
    if let Some(Value::Array(bs)) = root.get_mut("building") {
        for b in bs {
            fill(&pb, b);
            if let Some(Value::Array(rs)) = b.as_table_mut().and_then(|t| t.get_mut("research")) {
                for r in rs {
                    let t = r.as_table_mut().ok_or("a research line isn't a table")?;
                    t.entry("cost").or_insert_with(|| toml::from_str::<Value>("matter = 100\nenergy = 100").unwrap());
                    t.entry("time").or_insert(Value::Float(60.0));
                }
            }
        }
    }
    let text = toml::to_string(&v).map_err(|e| e.to_string())?;
    let mut f = Faction::parse(&text).map_err(|e| e.to_string())?;
    let name = f.faction.name.clone();
    f.faction.template.get_or_insert(name);
    Ok(f)
}

/// Costs up to their minimums, then anything worth more than its socket
/// allows costs more until it isn't. Returns what was raised.
pub fn fit(f: &mut Faction, levers: &Levers, rules: &Rules) -> Vec<String> {
    let mut raised = Vec::new();
    for _ in 0..80 {
        snap_costs(levers, f, rules);
        let rep = report(levers, f, rules);
        let over = over(f, &rep);
        if over.is_empty() {
            break;
        }
        for (kind, id, name, ..) in over {
            if !raised.contains(&name) {
                raised.push(name);
            }
            let up = |c: &mut crate::data::Cost| {
                c.matter = (c.matter as f64 * 1.15).ceil() as u32 + 5;
                if c.energy > 0 {
                    c.energy = (c.energy as f64 * 1.15).ceil() as u32 + 5;
                }
            };
            match kind {
                Kind::Unit => {
                    if let Some(u) = f.units.iter_mut().find(|u| u.id == id) {
                        up(&mut u.cost);
                    }
                }
                Kind::Building => {
                    if let Some(b) = f.buildings.iter_mut().find(|b| b.id == id) {
                        up(&mut b.cost);
                    }
                }
                Kind::Research => {
                    if let Some(r) = f.buildings.iter_mut().flat_map(|b| b.research.iter_mut()).find(|r| r.id == id) {
                        up(&mut r.cost);
                    }
                }
            }
        }
    }
    raised
}

/// Every item's socket, by kind and id, for checks.
pub fn sockets(f: &Faction) -> BTreeMap<(Kind, String), Socket> {
    let mut m = BTreeMap::new();
    for u in &f.units {
        if let Some(s) = &u.socket {
            m.insert((Kind::Unit, u.id.clone()), s.clone());
        }
    }
    for b in &f.buildings {
        if let Some(s) = &b.socket {
            m.insert((Kind::Building, b.id.clone()), s.clone());
        }
        for r in &b.research {
            if let Some(s) = &r.socket {
                m.insert((Kind::Research, r.id.clone()), s.clone());
            }
        }
    }
    m
}

/// What a template's player can't change: the wires, how many of each start
/// in play, and the sockets.
pub type Fixed = (Vec<edit::Wire>, Vec<(String, u32)>, BTreeMap<(Kind, String), Socket>);

/// What a template's player can't change, to compare before and after a
/// change.
pub fn fixed(f: &Faction) -> Fixed {
    let starts = f.units.iter().map(|u| (u.id.clone(), u.start_count)).chain(f.buildings.iter().map(|b| (b.id.clone(), b.start_count))).collect();
    (edit::wires(f), starts, sockets(f))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{RULES_TOML, TERRAN_TOML, ZERG_TOML};

    fn setup() -> (Levers, Rules) {
        (Levers::standard(), Rules::parse(RULES_TOML).unwrap())
    }

    /// Every template is sound, every item in it a socket, nothing over its
    /// maximum, and the files are what `tools templates` makes now.
    #[test]
    fn the_templates_are_sound_and_up_to_date() {
        let (levers, rules) = setup();
        let names = names();
        assert_eq!(names, ["Brood War Terran", "Brood War Zerg", "Brood War Protoss", "Warcraft III Human"]);
        for (i, text) in TEMPLATES.iter().enumerate() {
            let f = Faction::parse(text).unwrap_or_else(|e| panic!("{}: {e}", names[i]));
            assert_eq!(f.faction.template.as_deref(), Some(names[i].as_str()));
            let problems: Vec<String> = crate::check::check_faction(&f, &rules).into_iter().filter(|p| p.kind != crate::check::Kind::CostRule).map(|p| p.to_string()).collect();
            assert!(problems.is_empty(), "{}: {problems:?}", names[i]);
            let items = f.units.len() + f.buildings.iter().map(|b| 1 + b.research.len()).sum::<usize>();
            assert_eq!(sockets(&f).len(), items, "{}: every item is a socket", names[i]);
            let rep = report(&levers, &f, &rules);
            assert_eq!(over(&f, &rep), Vec::new(), "{}", names[i]);
            // Nothing's changed since the files were made.
            let mut again = match i {
                0 => from_real(&Faction::parse(TERRAN_TOML).unwrap(), &names[0], f.faction.template_about.as_deref().unwrap(), "Brood War", &levers, &rules),
                1 => from_real(&brood_war_zerg(&Faction::parse(ZERG_TOML).unwrap()), &names[1], f.faction.template_about.as_deref().unwrap(), "Brood War", &levers, &rules),
                2 => from_outline(include_str!("../../../data/templates/outlines/brood_war_protoss.toml")).unwrap(),
                _ => from_outline(include_str!("../../../data/templates/outlines/warcraft_3_human.toml")).unwrap(),
            };
            fit(&mut again, &levers, &rules);
            assert!(again.to_toml() == f.to_toml(), "{} is out of date: run `cargo run -p autorts-tools -- templates`", names[i]);
        }
    }

    /// A template made from a real team keeps every one of its wires and start
    /// counts, and each socket allows what the real item is worth.
    #[test]
    fn a_template_keeps_the_real_teams_wires() {
        let (levers, rules) = setup();
        for (real, i) in [(Faction::parse(TERRAN_TOML).unwrap(), 0), (brood_war_zerg(&Faction::parse(ZERG_TOML).unwrap()), 1)] {
            let t = template(i).unwrap();
            assert_eq!(edit::wires(&t), edit::wires(&real));
            let starts = |f: &Faction| f.units.iter().map(|u| u.start_count).chain(f.buildings.iter().map(|b| b.start_count)).collect::<Vec<_>>();
            assert_eq!(starts(&t), starts(&real));
            let rep = report(&levers, &real, &rules);
            for ((kind, id), s) in sockets(&t) {
                if let Some(it) = rep.item(kind, &id) {
                    assert!(s.max.unwrap() >= it.points, "{id}: {:?} < {}", s.max, it.points);
                }
            }
        }
        // Brood War's Zerg: the Hatchery becomes a Lair, then a Hive, and the
        // Spire a Greater Spire; Drones don't build those.
        let z = template(1).unwrap();
        assert_eq!(z.building("hatchery").unwrap().upgrades, ["lair"]);
        assert_eq!(z.building("lair").unwrap().upgrades, ["hive"]);
        assert_eq!(z.building("spire").unwrap().upgrades, ["greater_spire"]);
        assert!(z.building("lair").unwrap().dropoff.len() == 2, "a Lair is still a Hatchery");
        // Warcraft III's Humans: Town Hall, Keep, Castle; and the towers.
        let h = template(3).unwrap();
        assert_eq!(h.building("town_hall").unwrap().upgrades, ["keep"]);
        assert_eq!(h.building("scout_tower").unwrap().upgrades, ["guard_tower", "cannon_tower", "arcane_tower"]);
        assert_eq!(h.unit("peasant").unwrap().start_count, 5);
    }

    /// What a socket was for is said from the real thing.
    #[test]
    fn a_socket_says_what_it_was() {
        let t = template(0).unwrap();
        assert_eq!(t.unit("marine").unwrap().socket.as_ref().unwrap().about, "Brood War's Marine: walks, 40 HP; ranged 6 every 0.63s at range 4, hits ground and air.");
        assert_eq!(
            t.building("barracks").unwrap().socket.as_ref().unwrap().about,
            "Brood War's Barracks: trains Marine, Firebat, Medic and Ghost; 1000 HP."
        );
    }
}
