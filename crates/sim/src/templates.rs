//! The rules of **the socket mode**, one of the game's four (the client's `mode.rs` lists
//! them); the campaign's team is one of these too.
//!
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
//! The bases (Henry, 2026-12-08: "I want the default to be an empty slate ...
//! just give them a name based on the shape of the sockets and have them as
//! abstract bases") have each team's shape with no game's names in it, and
//! start with every socket empty: an empty socket isn't in the team until it's
//! filled ("Out until filled"). The examples are the same teams with the real
//! names, every socket filled.
//!
//! Two small ones come first, "to start with" (Henry, 2026-12-09: "the full
//! faction-size sockets are a bit too intimidating at first"): the openings
//! of Brood War's Terran (up to the Academy) and Zerg (up to the Hydralisk
//! Den), cut from the full examples with their wires and maximums.
//!
//! `tools templates` makes the files: the examples in
//! `data/templates/examples/` (Brood War's Terran and Zerg, from the test
//! factions in `data/test_factions/`, Zerg with Lair, Hive and Greater Spire
//! as upgrades as in Brood War, the others
//! from hand-written outlines in `data/templates/outlines/`, and the openings
//! cut from Terran and Zerg), and a base from each in `data/templates/`.

use std::collections::BTreeMap;

use toml::Value;

use crate::data::{Ability, Attack, Building, Faction, Movement, Research, Rules, Socket, Stat, Targets, Unit};
use crate::edit;
use crate::points::{Flag, Kind, Levers, Report, report, snap_costs};

/// The bases, with every socket empty, as made by `tools templates`.
pub const BASES: [&str; 6] = [
    include_str!("../../../data/templates/one_gate.toml"),
    include_str!("../../../data/templates/two_techs.toml"),
    include_str!("../../../data/templates/add_ons.toml"),
    include_str!("../../../data/templates/one_hall.toml"),
    include_str!("../../../data/templates/three_gates.toml"),
    include_str!("../../../data/templates/tiered_hall.toml"),
];

/// The examples: real teams in the bases' shapes, every socket filled.
pub const EXAMPLES: [&str; 6] = [
    include_str!("../../../data/templates/examples/brood_war_terran_opening.toml"),
    include_str!("../../../data/templates/examples/brood_war_zerg_opening.toml"),
    include_str!("../../../data/templates/examples/brood_war_terran.toml"),
    include_str!("../../../data/templates/examples/brood_war_zerg.toml"),
    include_str!("../../../data/templates/examples/brood_war_protoss.toml"),
    include_str!("../../../data/templates/examples/warcraft_3_human.toml"),
];

/// The bases' names and what shape each is, as base `i` and example `i` have
/// it: (name, about).
pub const SHAPES: [(&str, &str); 6] = [
    ("One gate", "A small one to start with: one production building, a tech building that opens up two of its three units, and a worker that stays to build. The start of Brood War's Terran, up to the Academy (an example in Open...)."),
    ("Two techs", "A small one to start with: every unit comes from the hall, each tech building opening one up; a worker used up by what it builds, and a unit that gives supply. The start of Brood War's Zerg, up to the Hydralisk Den (an example in Open...)."),
    ("Add-ons", "Three production buildings, each with tech buildings of its own to open up its units, and a worker that stays to build. The shape of Brood War's Terran (an example in Open...)."),
    ("One hall", "Every unit comes from one building, which upgrades twice to open up the later ones; a worker used up by what it builds. The shape of Brood War's Zerg (an example in Open...)."),
    ("Three gates", "Three production buildings, opened up by a long chain of tech buildings; a worker that starts a building and leaves. The shape of Brood War's Protoss (an example in Open...)."),
    ("Tiered hall", "A hall that upgrades twice, each step opening a tier, and a tower that upgrades three ways. The shape of Warcraft III's Humans (an example in Open...)."),
];

fn names_in(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| Faction::parse(t).map_or_else(|e| format!("broken template: {e}"), |f| f.faction.name)).collect()
}

/// The bases' names, in order.
pub fn base_names() -> Vec<String> {
    names_in(&BASES)
}

/// The examples' names, in order.
pub fn example_names() -> Vec<String> {
    names_in(&EXAMPLES)
}

pub fn base(i: usize) -> Option<Faction> {
    Faction::parse(BASES.get(i)?).ok()
}

pub fn example(i: usize) -> Option<Faction> {
    Faction::parse(EXAMPLES.get(i)?).ok()
}

/// Whether an item's socket is empty.
pub fn is_empty(f: &Faction, n: &edit::Node) -> bool {
    socket(f, n).is_some_and(|s| s.empty)
}

fn empty_ids(f: &Faction) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let e = |s: &Option<Socket>| s.as_ref().is_some_and(|s| s.empty);
    for u in &f.units {
        if e(&u.socket) {
            out.insert(u.id.clone());
        }
    }
    for b in &f.buildings {
        if e(&b.socket) {
            out.insert(b.id.clone());
        }
        for r in &b.research {
            if e(&r.socket) || e(&b.socket) {
                out.insert(r.id.clone());
            }
        }
    }
    out
}

/// The team as it plays: the filled sockets only, and whatever in them points
/// at an empty one left out (an ability waiting on an empty research, a
/// worker's building that isn't there, a research effect on an empty unit, and
/// gathering inside with no building on a node of that resource left).
pub fn playable(f: &Faction) -> Faction {
    let empty = empty_ids(f);
    if empty.is_empty() {
        return f.clone();
    }
    let on_nodes: Vec<String> = f.buildings.iter().filter(|b| !empty.contains(&b.id)).filter_map(|b| b.on_node).map(|r| format!("{r:?}").to_lowercase()).collect();
    let gone = |v: &Value| v.as_str().is_some_and(|s| empty.contains(s));
    let keep_list = |t: &mut toml::Table, key: &str| {
        if let Some(Value::Array(a)) = t.get_mut(key) {
            a.retain(|x| !gone(x));
        }
    };
    let Ok(mut v) = Value::try_from(f) else { return f.clone() };
    let Some(root) = v.as_table_mut() else { return f.clone() };
    if let Some(Value::Array(units)) = root.get_mut("unit") {
        units.retain(|u| !u.get("id").is_some_and(gone));
        for u in units.iter_mut().filter_map(Value::as_table_mut) {
            keep_list(u, "requires");
            if let Some(Value::Array(abs)) = u.get_mut("ability") {
                abs.retain(|a| {
                    let waits = a.get("research").is_some_and(gone) || a.get("summons").and_then(|s| s.get("unit")).is_some_and(gone);
                    let nowhere_inside = a.get("inside").and_then(Value::as_bool) == Some(true)
                        && !a.get("resource").and_then(Value::as_str).is_some_and(|r| on_nodes.iter().any(|n| n == r));
                    let into_gone = a.get("into").and_then(Value::as_array).is_some_and(|i| i.iter().all(gone));
                    // A worker whose buildings are all empty builds nothing yet.
                    let builds_gone = a.get("buildings").and_then(Value::as_array).is_some_and(|i| !i.is_empty() && i.iter().all(gone));
                    !waits && !into_gone && !builds_gone && !nowhere_inside
                });
                for a in abs.iter_mut().filter_map(Value::as_table_mut) {
                    keep_list(a, "into");
                    keep_list(a, "buildings");
                }
            }
        }
    }
    if let Some(Value::Array(buildings)) = root.get_mut("building") {
        buildings.retain(|b| !b.get("id").is_some_and(gone));
        for b in buildings.iter_mut().filter_map(Value::as_table_mut) {
            keep_list(b, "trains");
            keep_list(b, "requires");
            keep_list(b, "upgrades");
            if let Some(Value::Array(rs)) = b.get_mut("research") {
                rs.retain(|r| !r.get("id").is_some_and(gone));
                for r in rs.iter_mut().filter_map(Value::as_table_mut) {
                    keep_list(r, "requires");
                    if let Some(Value::Array(es)) = r.get_mut("effects") {
                        for e in es.iter_mut().filter_map(Value::as_table_mut) {
                            keep_list(e, "units");
                        }
                        es.retain(|e| e.get("units").and_then(Value::as_array).is_none_or(|u| !u.is_empty()));
                    }
                }
            }
        }
    }
    toml::to_string(&v).ok().and_then(|t| Faction::parse(&t).ok()).unwrap_or_else(|| f.clone())
}

/// The openings to start with: which example each is cut from (by name),
/// what it keeps, its name and what it was.
pub const OPENINGS: [(&str, &[&str], &str, &str); 2] = [
    (
        "Brood War Terran",
        &["command_center", "scv", "supply_depot", "refinery", "barracks", "marine", "academy", "firebat", "medic", "u238_shells", "caduceus_reactor"],
        "Brood War Terran opening",
        "StarCraft: Brood War (1998), the Terran up to the Academy: Marines from the Barracks, then Firebats and Medics once there's an Academy; SCVs that stay to build.",
    ),
    (
        "Brood War Zerg",
        &["hatchery", "drone", "overlord", "extractor", "spawning_pool", "metabolic_boost", "zergling", "hydralisk_den", "grooved_spines", "hydralisk"],
        "Brood War Zerg opening",
        "StarCraft: Brood War (1998), the Zerg up to the Hydralisk Den: Zerglings and Hydralisks hatch at the Hatchery once their tech building is up; Drones are used up by what they build; Overlords give supply.",
    ),
];

/// The start of a real team: an example cut down to the items in `keep`,
/// with whatever in them pointed at the rest left out. Its sockets, wires and
/// maximums are the example's.
pub fn opening(example: &Faction, keep: &[&str], name: &str, about: &str) -> Faction {
    let mut f = example.clone();
    let out = |id: &str, s: &mut Option<Socket>| {
        if !keep.contains(&id)
            && let Some(s) = s
        {
            s.empty = true;
        }
    };
    for u in &mut f.units {
        out(&u.id, &mut u.socket);
    }
    for b in &mut f.buildings {
        out(&b.id, &mut b.socket);
        for r in &mut b.research {
            out(&r.id, &mut r.socket);
        }
    }
    let mut f = playable(&f);
    f.faction.name = name.to_string();
    f.faction.template = Some(name.to_string());
    f.faction.template_about = Some(about.to_string());
    f
}

/// Every unit, building and research line, as nodes.
pub fn all_nodes(f: &Faction) -> Vec<edit::Node> {
    use edit::Node;
    let mut out: Vec<Node> = f.units.iter().map(|u| Node::Unit(u.id.clone())).collect();
    for b in &f.buildings {
        out.push(Node::Building(b.id.clone()));
        out.extend(b.research.iter().map(|r| Node::Research(r.id.clone())));
    }
    out
}

/// What a socket needs filled before it can be: the building it's in (for a
/// research line), what it requires, what it's upgraded from, and something
/// filled that trains or builds it (or, for a form, the unit it comes from),
/// unless it starts in play. Empty if it can be filled now.
pub fn needs(f: &Faction, n: &edit::Node) -> Vec<edit::Node> {
    use edit::Node;
    let filled = |n: &Node| !is_empty(f, n);
    let mut out: Vec<Node> = Vec::new();
    let mut all = |ns: Vec<Node>| {
        for n in ns {
            if !filled(&n) && !out.contains(&n) {
                out.push(n);
            }
        }
    };
    let wires = edit::wires(f);
    let into = |kind: edit::WireKind| -> Vec<Node> { wires.iter().filter(|w| w.kind == kind && w.to == *n).map(|w| w.from.clone()).collect() };
    match n {
        Node::Research(id) => {
            let holder = f.buildings.iter().find(|b| b.research.iter().any(|r| r.id == *id));
            all(holder.map(|b| vec![Node::Building(b.id.clone())]).unwrap_or_default());
            all(into(edit::WireKind::Requires));
        }
        Node::Building(id) => {
            all(into(edit::WireKind::Requires));
            let b = f.building(id);
            if let Some(p) = edit::upgraded_from(f, id) {
                all(vec![Node::Building(p.to_string())]);
            } else if b.is_some_and(|b| b.start_count == 0) {
                let builders = into(edit::WireKind::Builds);
                if !builders.iter().any(filled) {
                    all(builders.into_iter().take(1).collect());
                }
            }
        }
        Node::Unit(id) => {
            all(into(edit::WireKind::Requires));
            if f.unit(id).is_some_and(|u| u.start_count == 0) {
                let mut makers = into(edit::WireKind::Trains);
                makers.extend(into(edit::WireKind::TurnsInto));
                makers.extend(into(edit::WireKind::Summons));
                if !makers.iter().any(filled) {
                    all(makers.into_iter().take(1).collect());
                }
            }
        }
    }
    out
}

/// The filled sockets that would be left needing this one if it were
/// emptied.
pub fn needed_by(f: &Faction, n: &edit::Node) -> Vec<edit::Node> {
    let mut g = f.clone();
    set_empty(&mut g, n, true);
    let mut out = Vec::new();
    for m in all_nodes(&g) {
        if m != *n && !is_empty(&g, &m) && !needs(&g, &m).is_empty() {
            out.push(m);
        }
    }
    out
}

/// Fills or empties a socket.
pub fn set_empty(f: &mut Faction, n: &edit::Node, empty: bool) {
    use edit::Node;
    let s = match n {
        Node::Unit(id) => f.units.iter_mut().find(|u| u.id == *id).and_then(|u| u.socket.as_mut()),
        Node::Building(id) => f.buildings.iter_mut().find(|b| b.id == *id).and_then(|b| b.socket.as_mut()),
        Node::Research(id) => f.buildings.iter_mut().flat_map(|b| b.research.iter_mut()).find(|r| r.id == *id).and_then(|r| r.socket.as_mut()),
    };
    if let Some(s) = s {
        s.empty = empty;
    }
}

/// An item's socket, by its node.
pub fn socket<'a>(f: &'a Faction, n: &edit::Node) -> Option<&'a Socket> {
    match n {
        edit::Node::Unit(id) => f.unit(id)?.socket.as_ref(),
        edit::Node::Building(id) => f.building(id)?.socket.as_ref(),
        edit::Node::Research(id) => f.buildings.iter().flat_map(|b| &b.research).find(|r| r.id == *id)?.socket.as_ref(),
    }
}

/// The items worth more than their socket's maximum, counting their copies in
/// play at the start: (kind, id, name, points, maximum). A small slack allows
/// for rounding.
pub fn over(f: &Faction, rep: &Report) -> Vec<(Kind, String, String, f64, f64)> {
    let mut out = Vec::new();
    let mut check = |kind: Kind, id: &str, s: &Option<Socket>| {
        if let (Some(max), Some(it)) = (s.as_ref().and_then(|s| s.max), rep.item(kind, id))
            && it.socket_points() > max + 0.01
        {
            out.push((kind, id.to_string(), it.name.clone(), it.socket_points(), max));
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

/// What starts in play with more combat points than that allows (Henry,
/// 2026-12-09): (kind, id, name, combat points, the most allowed).
pub fn fights_at_start(rep: &Report) -> Vec<(Kind, String, String, f64, f64)> {
    rep.items
        .iter()
        .filter_map(|it| {
            it.flags.iter().find_map(|f| match *f {
                Flag::FightsAtStart { combat, most } => Some((it.kind, it.id.clone(), it.name.clone(), combat, most)),
                _ => None,
            })
        })
        .collect()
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

/// Whether a real unit's ability goes into its socket's plain contents: building,
/// gathering, turning into another unit, summoning one, or waiting on a research.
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
    // A worker doesn't fight much, and nothing else that starts in play
    // fights at all (Henry, 2026-12-09).
    if u.abilities.iter().any(|a| matches!(a, Ability::Gather { .. })) {
        p.attacks = vec![Attack { kind: crate::data::AttackType::Melee, damage: 5.0, cooldown: 1.0, range: 0.5, min_range: 0.0, targets: Targets::Ground, area: None, effects: Vec::new(), note: None }];
    } else if u.start_count > 0 {
        p.attacks.clear();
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
/// are in Brood War (the test faction Zerg has them as buildings of their
/// own). An upgrade has the roles of what it comes from.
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
    // Swimming isn't in v1 of the game (Henry, 2026-12-18): a template's units don't swim.
    let mut dry = real.clone();
    for u in &mut dry.units {
        u.movement.retain(|m| *m != Movement::Swim);
        if u.movement.is_empty() && u.speed > 0.0 {
            u.movement.push(Movement::Walk);
        }
    }
    let real = &dry;
    let rep = report(levers, real, rules);
    let max = |kind: Kind, id: &str| rep.item(kind, id).map(|i| ceil5(i.socket_points()));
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
            p.socket = Some(Socket { max: max(Kind::Unit, &u.id), about: describe_unit(real, u, game), empty: false, locked: false, fixed_price: false });
            p
        })
        .collect();
    f.buildings = real
        .buildings
        .iter()
        .map(|b| {
            let mut p = plain_from_building(b);
            p.socket = Some(Socket { max: max(Kind::Building, &b.id), about: describe_building(real, b, game), empty: false, locked: false, fixed_price: false });
            for r in &mut p.research {
                r.socket = Some(Socket { max: max(Kind::Research, &r.id), about: describe_research(real, r, game), empty: false, locked: false, fixed_price: false });
            }
            p
        })
        .collect();
    f
}

/// A base from an example: the same sockets, wires, start counts and
/// maximums, with names that only say what shape each socket is ("Hall",
/// "Worker", "Production 2", "Unit 5", "Research 3"), and every
/// socket empty.
pub fn abstract_base(example: &Faction, name: &str, about: &str) -> Faction {
    // Names first, by role, and ids from them.
    let parent = |id: &str| edit::upgraded_from(example, id).map(str::to_string);
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    let mut next = |kind: &'static str| {
        let n = count.entry(kind).or_insert(0);
        *n += 1;
        *n
    };
    for b in &example.buildings {
        let role = if b.start_count > 0 {
            "Hall".to_string()
        } else if parent(&b.id).is_some() {
            continue;
        } else if b.on_node.is_some() {
            "Node building".to_string()
        } else if !b.trains.is_empty() {
            format!("Production {}", next("production"))
        } else if b.supply_provided > 0.0 && b.research.is_empty() {
            format!("Supply {}", next("supply"))
        } else {
            format!("Tech {}", next("tech"))
        };
        names.insert(b.id.clone(), role);
    }
    // An upgrade is named after what it comes from: "Hall II".
    for _ in 0..example.buildings.len() {
        for b in &example.buildings {
            if let Some(p) = parent(&b.id)
                && let Some(pn) = names.get(&p).cloned()
                && !names.contains_key(&b.id)
            {
                let (stem, level) = match pn.rsplit_once(' ') {
                    Some((stem, l)) if l.chars().all(|c| c == 'I') => (stem.to_string(), l.len() + 1),
                    _ => (pn.clone(), 2),
                };
                // Two upgrades of the same thing get a letter each.
                let siblings = example.buildings.iter().filter(|x| parent(&x.id).as_deref() == Some(p.as_str())).count();
                let mut name = format!("{stem} {}", "I".repeat(level));
                if siblings > 1 {
                    let i = example.buildings.iter().filter(|x| parent(&x.id).as_deref() == Some(p.as_str())).position(|x| x.id == b.id).unwrap_or(0);
                    name = format!("{name}{}", (b'a' + i as u8) as char);
                }
                names.insert(b.id.clone(), name);
            }
        }
    }
    let sources: BTreeMap<String, String> = edit::wires(example)
        .into_iter()
        .filter(|w| matches!(w.kind, edit::WireKind::TurnsInto | edit::WireKind::Summons))
        .map(|w| (edit::node_id(&w.to).to_string(), edit::node_id(&w.from).to_string()))
        .collect();
    for u in &example.units {
        let builds = u.abilities.iter().any(|a| matches!(a, Ability::Build { .. }));
        let role = if u.start_count > 0 && builds {
            "Worker".to_string()
        } else if u.supply_provided > 0.0 {
            format!("Supply unit {}", next("supply unit"))
        } else if u.start_count > 0 {
            format!("Starting unit {}", next("starting"))
        } else {
            format!("Unit {}", next("unit"))
        };
        names.insert(u.id.clone(), role);
    }
    // A form or summoned unit is named after what it comes from.
    for u in &example.units {
        if u.socket.as_ref().is_some_and(|s| s.max.is_none())
            && let Some(src) = sources.get(&u.id).and_then(|s| names.get(s)).cloned()
        {
            names.insert(u.id.clone(), format!("{src}, changed"));
        }
    }
    for r in example.buildings.iter().flat_map(|b| &b.research) {
        let n = next("research");
        names.insert(r.id.clone(), format!("Research {n}"));
    }
    let slug = |s: &str| s.to_lowercase().replace([' ', ','], "_").replace("__", "_");
    let ids: BTreeMap<String, String> = names.iter().map(|(id, n)| (id.clone(), slug(n))).collect();

    // Every id, and every reference to one, renamed; every name, socket line
    // and ability name made plain.
    let mut v = Value::try_from(example).expect("a faction is a table");
    rename(&mut v, &ids);
    let mut f: Faction = toml::to_string(&v).ok().and_then(|t| Faction::parse(&t).ok()).expect("it still reads");
    f.faction.name = name.into();
    f.faction.template = Some(name.into());
    f.faction.template_about = Some(about.into());
    f.faction.layout.clear();
    let by_id: BTreeMap<String, String> = ids.iter().map(|(old, new)| (new.clone(), names[old].clone())).collect();
    for u in &mut f.units {
        u.name = by_id.get(&u.id).cloned().unwrap_or_else(|| u.id.clone());
        for a in &mut u.abilities {
            if let Ok(v) = Value::try_from(&*a) {
                let kind = v.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
                // The plain ability's name, or its kind's; gathering says what.
                let resource = v.get("resource").and_then(Value::as_str).filter(|_| kind == "gather");
                let name = match resource {
                    Some(r) => format!("Gather {r}"),
                    None => edit::default_ability(&kind).map(|p| p.name().to_string()).unwrap_or_else(|| {
                        let k = kind.replace('_', " ");
                        format!("{}{}", k.get(..1).unwrap_or("").to_uppercase(), k.get(1..).unwrap_or(""))
                    }),
                };
                set_ability_name(a, &name);
            }
        }
    }
    for b in &mut f.buildings {
        b.name = by_id.get(&b.id).cloned().unwrap_or_else(|| b.id.clone());
        for r in &mut b.research {
            r.name = by_id.get(&r.id).cloned().unwrap_or_else(|| r.id.clone());
        }
    }
    let shape = f.clone();
    let about_of = |n: &edit::Node| shape_about(&shape, n);
    for u in &mut f.units {
        let a = about_of(&edit::Node::Unit(u.id.clone()));
        if let Some(s) = u.socket.as_mut() {
            (s.about, s.empty) = (a, true);
        }
    }
    for b in &mut f.buildings {
        let a = about_of(&edit::Node::Building(b.id.clone()));
        if let Some(s) = b.socket.as_mut() {
            (s.about, s.empty) = (a, true);
        }
        for r in &mut b.research {
            let a = about_of(&edit::Node::Research(r.id.clone()));
            if let Some(s) = r.socket.as_mut() {
                (s.about, s.empty) = (a, true);
            }
        }
    }
    f
}

fn set_ability_name(a: &mut Ability, to: &str) {
    if let Ok(mut v) = Value::try_from(&*a) {
        if let Some(t) = v.as_table_mut() {
            t.insert("name".into(), Value::String(to.into()));
        }
        if let Ok(b) = v.try_into() {
            *a = b;
        }
    }
}

/// Renames ids wherever they're named: as an item's id, and in the lists and
/// fields that point at items.
fn rename(v: &mut Value, ids: &BTreeMap<String, String>) {
    const REFS: [&str; 8] = ["id", "requires", "trains", "upgrades", "buildings", "into", "units", "unit"];
    let swap = |x: &mut Value| {
        if let Value::String(s) = x
            && let Some(n) = ids.get(s.as_str())
        {
            *s = n.clone();
        }
    };
    match v {
        Value::Table(t) => {
            for (k, x) in t.iter_mut() {
                let is_ref = REFS.contains(&k.as_str()) || (k == "research" && x.is_str());
                match x {
                    Value::String(_) if is_ref => swap(x),
                    Value::Array(a) if is_ref && a.iter().all(Value::is_str) => a.iter_mut().for_each(swap),
                    _ => rename(x, ids),
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| rename(x, ids)),
        _ => {}
    }
}

/// What shape a socket is, in a line: its role, and what it's wired to.
fn shape_about(f: &Faction, n: &edit::Node) -> String {
    use edit::{Node, WireKind};
    let wires = edit::wires(f);
    let name = |n: &Node| match n {
        Node::Unit(id) => f.unit(id).map_or(id.clone(), |u| u.name.clone()),
        Node::Building(id) => f.building(id).map_or(id.clone(), |b| b.name.clone()),
        Node::Research(id) => f.buildings.iter().flat_map(|b| &b.research).find(|r| r.id == *id).map_or(id.clone(), |r| r.name.clone()),
    };
    let list = |ns: Vec<Node>| -> String {
        let n: Vec<String> = ns.iter().map(name).collect();
        match n.len() {
            0 => String::new(),
            1 => n[0].clone(),
            _ => format!("{} and {}", n[..n.len() - 1].join(", "), n[n.len() - 1]),
        }
    };
    let from = |k: WireKind| -> Vec<Node> { wires.iter().filter(|w| w.kind == k && w.to == *n).map(|w| w.from.clone()).collect() };
    let to = |k: WireKind| -> Vec<Node> { wires.iter().filter(|w| w.kind == k && w.from == *n).map(|w| w.to.clone()).collect() };
    let mut parts: Vec<String> = Vec::new();
    let add = |parts: &mut Vec<String>, label: &str, ns: Vec<Node>| {
        if !ns.is_empty() {
            parts.push(format!("{label} {}", list(ns)));
        }
    };
    match n {
        Node::Unit(id) => {
            let u = f.unit(id);
            if let Some(u) = u.filter(|u| u.start_count > 0) {
                parts.push(format!("{} start in play", u.start_count));
            }
            add(&mut parts, "trained at", from(WireKind::Trains));
            add(&mut parts, "comes from", from(WireKind::TurnsInto).into_iter().chain(from(WireKind::Summons)).collect());
            add(&mut parts, "requires", from(WireKind::Requires));
            add(&mut parts, "builds", to(WireKind::Builds));
            add(&mut parts, "turns into", to(WireKind::TurnsInto).into_iter().chain(to(WireKind::Summons)).collect());
            add(&mut parts, "improved by", from(WireKind::Improves));
            add(&mut parts, "has an ability unlocked by", from(WireKind::Unlocks));
            if let Some(u) = u {
                if u.movement.contains(&Movement::Fly) {
                    parts.push("starts as a flier".into());
                }
                if u.supply_provided > 0.0 {
                    parts.push("starts giving supply".into());
                }
            }
        }
        Node::Building(id) => {
            let b = f.building(id);
            if let Some(b) = b.filter(|b| b.start_count > 0) {
                parts.push(format!("{} start in play", b.start_count));
            }
            add(&mut parts, "built by", from(WireKind::Builds));
            add(&mut parts, "upgraded from", from(WireKind::UpgradesInto));
            add(&mut parts, "requires", from(WireKind::Requires));
            add(&mut parts, "trains", to(WireKind::Trains));
            add(&mut parts, "upgrades into", to(WireKind::UpgradesInto));
            add(&mut parts, "required first for", to(WireKind::Requires));
            if let Some(b) = b {
                if !b.research.is_empty() {
                    parts.push(format!("holds {}", list(b.research.iter().map(|r| Node::Research(r.id.clone())).collect())));
                }
                if !b.dropoff.is_empty() {
                    parts.push("starts as a drop-off".into());
                }
                if b.supply_provided > 0.0 {
                    parts.push("starts giving supply".into());
                }
                if b.on_node.is_some() {
                    parts.push("starts on an energy node".into());
                }
            }
        }
        Node::Research(id) => {
            let holder = f.buildings.iter().find(|b| b.research.iter().any(|r| r.id == *id));
            if let Some(h) = holder {
                parts.push(format!("in {}", h.name));
            }
            add(&mut parts, "requires", from(WireKind::Requires));
            add(&mut parts, "improves", to(WireKind::Improves));
            add(&mut parts, "unlocks an ability of", to(WireKind::Unlocks));
        }
    }
    let mut s = parts.join("; ");
    if let Some(c) = s.get(..1) {
        s = format!("{}{}", c.to_uppercase(), &s[1..]);
    }
    format!("{s}.")
}

/// A template from a hand-written outline: each unit, building and research
/// line gets the plain contents for whatever the outline doesn't say. An
/// outline's maximum is the real thing's points; what starts in play gets
/// room for its starting copies on top, at the plain contents' strength.
pub fn from_outline(text: &str, levers: &Levers, rules: &Rules) -> Result<Faction, String> {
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
    let rep = report(levers, &f, rules);
    let room = |kind: Kind, id: &str, s: &mut Option<Socket>| {
        if let (Some(s), Some(it)) = (s.as_mut(), rep.item(kind, id))
            && let Some(max) = s.max
            && it.starting > 0.0
        {
            s.max = Some(ceil5(max + it.starting));
        }
    };
    for u in &mut f.units {
        room(Kind::Unit, &u.id, &mut u.socket);
    }
    for b in &mut f.buildings {
        room(Kind::Building, &b.id, &mut b.socket);
    }
    Ok(f)
}

/// Costs up to their minimums, then anything worth more than its socket
/// allows costs more until it isn't (but not what has a fixed price: that's
/// left over its maximum). Returns what was raised.
pub fn fit(f: &mut Faction, levers: &Levers, rules: &Rules) -> Vec<String> {
    let mut raised = Vec::new();
    for _ in 0..80 {
        snap_costs(levers, f, rules);
        let rep = report(levers, f, rules);
        let held = sockets(f);
        let over: Vec<_> = over(f, &rep).into_iter().filter(|o| !held.get(&(o.0, o.1.clone())).is_some_and(|s| s.fixed_price)).collect();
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
/// in play, and the sockets (but not whether each is filled).
pub type Fixed = (Vec<edit::Wire>, Vec<(String, u32)>, BTreeMap<(Kind, String), Socket>);

/// What a template's player can't change, to compare before and after a
/// change.
pub fn fixed(f: &Faction) -> Fixed {
    let starts = f.units.iter().map(|u| (u.id.clone(), u.start_count)).chain(f.buildings.iter().map(|b| (b.id.clone(), b.start_count))).collect();
    let sockets = sockets(f).into_iter().map(|(k, mut s)| {
        s.empty = false;
        (k, s)
    });
    (edit::wires(f), starts, sockets.collect())
}

/// The prices of what has a fixed price (`Socket::fixed_price`), to compare
/// before and after a change: a unit's matter, energy, supply and build time, a
/// building's matter and energy, a research's costs and time.
pub fn fixed_prices(f: &Faction) -> Vec<(Kind, String, String)> {
    let held = |s: &Option<Socket>| s.as_ref().is_some_and(|s| s.fixed_price);
    let mut out = Vec::new();
    for u in f.units.iter().filter(|u| held(&u.socket)) {
        out.push((Kind::Unit, u.id.clone(), format!("{:?} {} {}", u.cost, u.supply, u.build_time)));
    }
    for b in &f.buildings {
        if held(&b.socket) {
            out.push((Kind::Building, b.id.clone(), format!("{:?}", b.cost)));
        }
        for r in b.research.iter().filter(|r| held(&r.socket)) {
            out.push((Kind::Research, r.id.clone(), format!("{:?} {:?} {}", r.cost, r.cost_per_level, r.time)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::RULES_TOML;
    use crate::test_factions::{TERRAN_TOML, ZERG_TOML};

    fn setup() -> (Levers, Rules) {
        (Levers::standard(), Rules::parse(RULES_TOML).unwrap())
    }

    fn filled(f: &Faction) -> Faction {
        let mut g = f.clone();
        for n in all_nodes(f) {
            set_empty(&mut g, &n, false);
        }
        g
    }

    /// Every example and base is sound, every item in it a socket, nothing
    /// over its maximum, and the files are what `tools templates` makes now.
    #[test]
    fn the_templates_are_sound_and_up_to_date() {
        let (levers, rules) = setup();
        let names = example_names();
        assert_eq!(names, ["Brood War Terran opening", "Brood War Zerg opening", "Brood War Terran", "Brood War Zerg", "Brood War Protoss", "Warcraft III Human"]);
        assert_eq!(base_names(), ["One gate", "Two techs", "Add-ons", "One hall", "Three gates", "Tiered hall"]);
        for (i, text) in EXAMPLES.iter().enumerate() {
            let f = Faction::parse(text).unwrap_or_else(|e| panic!("{}: {e}", names[i]));
            assert_eq!(f.faction.template.as_deref(), Some(names[i].as_str()));
            let problems: Vec<String> = crate::check::check_faction(&f, &rules).into_iter().filter(|p| p.kind != crate::check::Kind::CostRule).map(|p| p.to_string()).collect();
            assert!(problems.is_empty(), "{}: {problems:?}", names[i]);
            let items = f.units.len() + f.buildings.iter().map(|b| 1 + b.research.len()).sum::<usize>();
            assert_eq!(sockets(&f).len(), items, "{}: every item is a socket", names[i]);
            assert!(empty_ids(&f).is_empty(), "an example is filled in");
            let rep = report(&levers, &f, &rules);
            assert_eq!(over(&f, &rep), Vec::new(), "{}", names[i]);
            // Nothing's changed since the files were made.
            let mut again = match i {
                0 | 1 => {
                    let (from, keep, name, about) = OPENINGS[i];
                    let full = (0..EXAMPLES.len()).filter_map(example).find(|e| e.faction.name == from).unwrap();
                    opening(&full, keep, name, about)
                }
                2 => from_real(&Faction::parse(TERRAN_TOML).unwrap(), &names[2], f.faction.template_about.as_deref().unwrap(), "Brood War", &levers, &rules),
                3 => from_real(&brood_war_zerg(&Faction::parse(ZERG_TOML).unwrap()), &names[3], f.faction.template_about.as_deref().unwrap(), "Brood War", &levers, &rules),
                4 => from_outline(include_str!("../../../data/templates/outlines/brood_war_protoss.toml"), &levers, &rules).unwrap(),
                _ => from_outline(include_str!("../../../data/templates/outlines/warcraft_3_human.toml"), &levers, &rules).unwrap(),
            };
            fit(&mut again, &levers, &rules);
            assert!(again.to_toml() == f.to_toml(), "{} is out of date: run `cargo run -p autorts-tools -- templates`", names[i]);
            // Its base: the same shape, empty, and up to date.
            let b = base(i).unwrap();
            assert!(abstract_base(&f, SHAPES[i].0, SHAPES[i].1).to_toml() == b.to_toml(), "{} is out of date", SHAPES[i].0);
            assert_eq!(empty_ids(&b).len(), items, "a base starts empty");
            assert_eq!(edit::wires(&b).len(), edit::wires(&f).len());
            let full = filled(&b);
            let problems: Vec<String> = crate::check::check_faction(&full, &rules).into_iter().filter(|p| p.kind != crate::check::Kind::CostRule).map(|p| p.to_string()).collect();
            assert!(problems.is_empty(), "{} filled: {problems:?}", SHAPES[i].0);
            // Nothing in a base says what game it came from, but its own
            // line about the shape.
            let text = BASES[i].lines().filter(|l| !l.starts_with("template_about")).collect::<Vec<_>>().join("\n").to_lowercase();
            for word in ["marine", "zergling", "zealot", "footman", "hatchery", "nexus", "brood war's", "warcraft iii's"] {
                assert!(!text.contains(word), "{}: {word}", SHAPES[i].0);
            }
        }
    }

    /// An example made from a real team keeps every one of its wires and start
    /// counts, and each socket allows what the real item is worth.
    #[test]
    fn an_example_keeps_the_real_teams_wires() {
        let (levers, rules) = setup();
        for (real, i) in [(Faction::parse(TERRAN_TOML).unwrap(), 2), (brood_war_zerg(&Faction::parse(ZERG_TOML).unwrap()), 3)] {
            let t = example(i).unwrap();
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
        let z = example(3).unwrap();
        assert_eq!(z.building("hatchery").unwrap().upgrades, ["lair"]);
        assert_eq!(z.building("lair").unwrap().upgrades, ["hive"]);
        assert_eq!(z.building("spire").unwrap().upgrades, ["greater_spire"]);
        assert!(z.building("lair").unwrap().dropoff.len() == 2, "a Lair is still a Hatchery");
        let h = example(5).unwrap();
        assert_eq!(h.building("town_hall").unwrap().upgrades, ["keep"]);
        assert_eq!(h.building("scout_tower").unwrap().upgrades, ["guard_tower", "cannon_tower", "arcane_tower"]);
        assert_eq!(h.unit("peasant").unwrap().start_count, 5);
    }

    /// An opening is the start of its full example: the same sockets and
    /// wires, cut off, small enough to start with, and still playable from
    /// what it has (a worker that builds every building in it).
    #[test]
    fn an_opening_is_the_start_of_a_real_team() {
        for (i, (from, keep, _, _)) in OPENINGS.iter().enumerate() {
            let o = example(i).unwrap();
            let full = (0..EXAMPLES.len()).filter_map(example).find(|e| e.faction.name == *from).unwrap();
            let (all_wires, all_starts, all_sockets) = fixed(&full);
            let (wires, starts, sockets) = fixed(&o);
            for (k, s) in &sockets {
                assert_eq!(all_sockets.get(k), Some(s), "{from}: {k:?} as in the full team");
            }
            for w in &wires {
                assert!(all_wires.contains(w), "{from}: {w:?}");
            }
            for st in &starts {
                assert!(all_starts.contains(st), "{from}: {st:?}");
            }
            assert_eq!(sockets.len(), keep.len());
            assert!((9..=11).contains(&keep.len()), "small");
            let names: Vec<String> = base(i).unwrap().buildings.iter().map(|b| b.name.clone()).collect();
            assert!(names.iter().any(|n| n == "Hall") && names.iter().any(|n| n == "Node building"), "{names:?}");
        }
        assert!(base(1).unwrap().units.iter().any(|u| u.name == "Supply unit 1"), "the Overlord's socket");
    }

    /// What a socket was for is said from the real thing in an example, and
    /// from its shape in a base.
    #[test]
    fn a_socket_says_what_it_was_or_what_shape_it_is() {
        let t = example(0).unwrap();
        assert_eq!(t.unit("marine").unwrap().socket.as_ref().unwrap().about, "Brood War's Marine: walks, 40 HP; ranged 6 every 0.63s at range 4, hits ground and air.");
        let h = base(5).unwrap();
        let names: Vec<&str> = h.buildings.iter().map(|b| b.name.as_str()).collect();
        assert!(names.contains(&"Hall") && names.contains(&"Hall II") && names.contains(&"Hall III"), "{names:?}");
        assert!(["IIa", "IIb", "IIc"].iter().all(|s| names.iter().any(|n| n.ends_with(s))), "the tower's three upgrades: {names:?}");
        assert_eq!(h.unit("worker").unwrap().socket.as_ref().unwrap().about.split(';').next(), Some("5 start in play"));
    }

    /// An empty socket isn't in the team, nor is anything in a filled one
    /// that points at it; a socket can be filled once what it needs is, and
    /// emptied once nothing filled needs it.
    #[test]
    fn empty_sockets_are_out_until_filled() {
        use edit::Node;
        let mut f = base(0).unwrap();
        let (main, worker) = (Node::Building("hall".into()), Node::Unit("worker".into()));
        assert!(needs(&f, &main).is_empty() && needs(&f, &worker).is_empty(), "what starts in play can be filled first");
        let prod = f.buildings.iter().find(|b| b.name == "Production 1").map(|b| Node::Building(b.id.clone())).unwrap();
        assert!(needs(&f, &prod).contains(&worker), "built by the worker");
        set_empty(&mut f, &main, false);
        set_empty(&mut f, &worker, false);
        let p = playable(&f);
        assert_eq!((p.units.len(), p.buildings.len()), (1, 1));
        let w = p.unit("worker").unwrap();
        assert!(w.abilities.iter().all(|a| !matches!(a, Ability::Gather { inside: true, .. })), "nothing to gather inside yet");
        assert!(w.abilities.iter().any(|a| matches!(a, Ability::Build { buildings, .. } if buildings == &["hall".to_string()])));
        assert!(needed_by(&f, &main).is_empty(), "the worker starts in play");
        assert!(needs(&f, &prod).is_empty());
        set_empty(&mut f, &prod, false);
        assert_eq!(needed_by(&f, &worker), vec![prod.clone()], "Production 1 needs a worker to build it");
        let (levers, rules) = setup();
        assert_eq!(report(&levers, &p, &rules).items.len(), 2);
        assert_eq!(playable(&f).buildings.len(), 2);
    }
}
