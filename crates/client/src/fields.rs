//! The side panel's fields on the army-building screen, made from an item's
//! data rather than written out one by one: a unit, building or research is
//! turned into a TOML value, every key becomes a row (a number to drag, a choice
//! to click through, a box to tick, a name to type), and a change is made on
//! the value and read back into the item.
//!
//! Wires (what trains what, what's required first, what turns into what) aren't
//! fields: they're made on the canvas.

use toml::Value;
use toml::map::Map;

/// A step into a value: a key of a table, or an element of an array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Key(String),
    Index(usize),
}

pub type Path = Vec<Seg>;

pub fn key(k: &str) -> Seg {
    Seg::Key(k.to_string())
}

/// How a number is shown and changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// Change per step of dragging.
    pub step: f64,
    pub min: f64,
    pub max: f64,
    /// Stored as a whole number.
    pub int: bool,
    /// Left out of the data when 0 (shown as NONE).
    pub optional: bool,
    pub decimals: usize,
}

const fn num(step: f64, min: f64, max: f64, decimals: usize) -> Spec {
    Spec { step, min, max, int: false, optional: false, decimals }
}

const fn int(step: f64, min: f64, max: f64) -> Spec {
    Spec { step, min, max, int: true, optional: false, decimals: 0 }
}

const fn opt(s: Spec) -> Spec {
    Spec { optional: true, min: 0.0, ..s }
}

/// The number specs, by key. Keys mean the same thing wherever they're found.
pub fn spec(key: &str) -> Option<Spec> {
    Some(match key {
        "matter" | "energy" => int(5.0, 0.0, 5000.0),
        "health" => num(5.0, 1.0, 5000.0, 0),
        "hp" => num(25.0, 1.0, 20000.0, 0),
        "health_regen" => num(0.05, 0.0, 50.0, 2),
        "speed" => num(0.05, 0.0, 10.0, 2),
        "sight" => num(0.5, 1.0, 20.0, 1),
        "supply" => num(0.5, 0.0, 20.0, 1),
        "supply_provided" => num(1.0, 0.0, 100.0, 0),
        "build_time" => num(0.5, 0.5, 600.0, 1),
        "start_count" => int(1.0, 0.0, 20.0),
        "lifetime" => opt(num(1.0, 0.0, 600.0, 0)),
        "melee" | "ranged" | "special" => num(1.0, 0.0, autorts_sim::data::MOST_DEFENSE, 0),
        "start" => num(5.0, 0.0, 1000.0, 0),
        "max" => num(5.0, 1.0, 1000.0, 0),
        "regen" => num(0.01, 0.0, 10.0, 2),
        "damage" => num(1.0, 0.5, 2000.0, 1),
        "cooldown" => num(0.05, 0.05, 120.0, 2),
        "range" => num(0.25, 0.25, autorts_sim::data::MOST_RANGE, 2),
        "min_range" => num(0.25, 0.0, 20.0, 2),
        "radius" => num(0.25, 0.25, 10.0, 2),
        "full_radius" => opt(num(0.25, 0.0, 10.0, 2)),
        "duration" => num(0.5, 0.5, 300.0, 1),
        "move_percent" | "attack_percent" | "defense_percent" | "attack_speed_percent" | "move_speed_percent" => num(1.0, 0.0, 100.0, 0),
        "percent" => num(1.0, 1.0, 100.0, 0),
        "damage_percent" => num(5.0, 0.0, 300.0, 0),
        "attack_range" => num(0.25, 0.0, autorts_sim::data::MOST_RANGE, 2),
        "melee_defense" | "ranged_defense" | "special_defense" => num(1.0, 0.0, autorts_sim::data::MOST_DEFENSE, 0),
        "damage_per_mana" => num(0.1, 0.0, 10.0, 1),
        "max_stacks" => int(1.0, 1.0, 20.0),
        "mana_cost" => num(5.0, 0.0, 1000.0, 0),
        "health_cost" => num(1.0, 0.0, 1000.0, 0),
        "health_per_mana" => num(0.1, 0.1, 50.0, 1),
        "amount" => num(1.0, 0.5, 500.0, 1),
        "time" => num(0.5, 0.5, 600.0, 1),
        "rate" => num(0.05, 0.05, 50.0, 2),
        "max_per_node" => opt(int(1.0, 0.0, 20.0)),
        "absorbs" => num(10.0, 0.0, 5000.0, 0),
        "count" => int(1.0, 1.0, 20.0),
        "production_slots" => int(1.0, 1.0, 10.0),
        "collection_speed" => num(0.1, 0.1, 10.0, 1),
        "levels" => int(1.0, 1.0, 10.0),
        "add" => num(0.5, 0.5, 100.0, 1),
        _ => return None,
    })
}

/// The choices for keys that take one of a few words.
pub fn choices(key: &str) -> Option<&'static [&'static str]> {
    Some(match key {
        "type" | "attack_type" => &["melee", "ranged", "special"],
        "targets" => &["ground", "air", "both"],
        "shape" => &["splash", "line", "cone", "bounce"],
        "mode" => &["stays", "leaves", "used_up"],
        "resource" => &["matter", "energy"],
        "sharing" => &["one_per_node", "multiples_ok"],
        "deposit" => &["carry_back", "instant"],
        "condition" => &["ground", "air", "water", "low_mana", "big"],
        "stat" => &["damage", "range", "defense", "speed", "sight", "max_mana", "attack_speed_percent"],
        "placement" => &["land", "coast", "water"],
        "on_node" => &["none", "matter", "energy"],
        "on" => &["self", "ally", "area", "aura"],
        _ => return None,
    })
}

/// Keys that are wires, or not for the panel.
fn hidden(key: &str) -> bool {
    matches!(key, "id" | "kind" | "note" | "cost_rule_exempt" | "trains" | "requires" | "buildings" | "into" | "units" | "modeled_on" | "layout" | "research" | "upgrades" | "socket" | "skin" | "skin2" | "template" | "template_about" | "team_color")
}

/// The label for a key.
pub fn label(key: &str) -> String {
    match key {
        "build_time" => "BUILD TIME (S)".into(),
        "health_regen" => "REGEN (HP/S)".into(),
        "cooldown" => "COOLDOWN (S)".into(),
        "duration" => "DURATION (S)".into(),
        "lifetime" => "LIFETIME (S)".into(),
        "speed" => "SPEED (TILES/S)".into(),
        "time" => "TIME (S)".into(),
        "hp" => "HP".into(),
        "start_count" => "IN PLAY AT START".into(),
        "supply_provided" => "SUPPLY GIVEN".into(),
        "full_radius" => "FULL DAMAGE TO".into(),
        "on_node" => "BUILT ON".into(),
        "max_per_node" => "MOST PER NODE".into(),
        "type" => "DAMAGE TYPE".into(),
        "cost_per_level" => "MORE PER LEVEL".into(),
        "attack" => "ATTACK".into(),
        "ability" => "ABILITY".into(),
        "effects" => "ON HIT".into(),
        "on" => "WHO".into(),
        "damage_percent" => "DAMAGE (%)".into(),
        "attack_speed_percent" => "ATTACK SPEED (%)".into(),
        "move_speed_percent" => "MOVE SPEED (%)".into(),
        "start" => "AT START".into(),
        "max" => "MOST".into(),
        "regen" => "REGEN (/S)".into(),
        k => k.replace('_', " ").to_uppercase(),
    }
}

/// What a row is.
#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    /// A group's title, with the path to remove it by, if it can be.
    Header { remove: Option<Path> },
    Number { path: Path, spec: Spec, value: f64 },
    Text { path: Path, value: String },
    Choice { path: Path, options: Vec<String>, current: usize },
    Toggle { path: Path, on: bool },
    /// Whether a word is in an array of words (movement, drop-off).
    Member { path: Path, member: String, on: bool },
    /// A button.
    Button(Act),
    /// Another rectangle (or research line) this one is wired to, or a research
    /// line in this building: clicking it selects that one. With a wire, it can
    /// be cut from here.
    Link { node: autorts_sim::edit::Node, wire: Option<autorts_sim::edit::Wire> },
    /// A line of text.
    Note,
}

/// What a button does to the value.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Adds this to the end of the array at the path (made if missing).
    Push(Path, Value),
    /// Puts this at the path (a table that was off).
    Put(Path, Value),
    /// Takes away what's at the path.
    Remove(Path),
    /// For the screen: choose an ability to add.
    ChooseAbility,
    /// For the screen: add a research line to the building.
    AddResearch,
    /// For the screen: add a building this one upgrades into.
    AddUpgrade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub indent: i32,
    pub label: String,
    pub field: Field,
}

fn row(indent: i32, label: impl Into<String>, field: Field) -> Row {
    Row { indent, label: label.into(), field }
}

pub fn get<'a>(v: &'a Value, path: &[Seg]) -> Option<&'a Value> {
    let mut at = v;
    for s in path {
        at = match s {
            Seg::Key(k) => at.as_table()?.get(k)?,
            Seg::Index(i) => at.as_array()?.get(*i)?,
        };
    }
    Some(at)
}

pub fn get_mut<'a>(v: &'a mut Value, path: &[Seg]) -> Option<&'a mut Value> {
    let mut at = v;
    for s in path {
        at = match s {
            Seg::Key(k) => at.as_table_mut()?.get_mut(k)?,
            Seg::Index(i) => at.as_array_mut()?.get_mut(*i)?,
        };
    }
    Some(at)
}

/// Sets a number, kept to its spec. An optional number set to 0 is taken out.
pub fn set_number(v: &mut Value, path: &[Seg], spec: Spec, x: f64) {
    let x = x.clamp(spec.min, spec.max);
    let x = if spec.int { x.round() } else { (x * 1000.0).round() / 1000.0 };
    let Some((last, parent)) = path.split_last() else { return };
    let Some(Value::Table(t)) = get_mut(v, parent) else { return };
    let Seg::Key(k) = last else { return };
    if spec.optional && x == 0.0 {
        t.remove(k);
    } else if spec.int {
        t.insert(k.clone(), Value::Integer(x as i64));
    } else {
        t.insert(k.clone(), Value::Float(x));
    }
}

/// Sets anything at a path, making the key if it's missing.
pub fn set(v: &mut Value, path: &[Seg], x: Value) {
    let Some((last, parent)) = path.split_last() else { return };
    match (get_mut(v, parent), last) {
        (Some(Value::Table(t)), Seg::Key(k)) => {
            t.insert(k.clone(), x);
        }
        (Some(Value::Array(a)), Seg::Index(i)) if *i < a.len() => a[*i] = x,
        _ => {}
    }
}

pub fn remove(v: &mut Value, path: &[Seg]) {
    let Some((last, parent)) = path.split_last() else { return };
    match (get_mut(v, parent), last) {
        (Some(Value::Table(t)), Seg::Key(k)) => {
            t.remove(k);
        }
        (Some(Value::Array(a)), Seg::Index(i)) if *i < a.len() => {
            a.remove(*i);
        }
        _ => {}
    }
}

pub fn push(v: &mut Value, path: &[Seg], x: Value) {
    if get(v, path).is_none() {
        set(v, path, Value::Array(Vec::new()));
    }
    if let Some(Value::Array(a)) = get_mut(v, path) {
        a.push(x);
    }
}

/// Ticks a word in or out of an array of words. Movement keeps to the rules:
/// flying is on its own, and climbing goes with walking.
pub fn toggle_member(v: &mut Value, path: &[Seg], member: &str) {
    if get(v, path).is_none() {
        set(v, path, Value::Array(Vec::new()));
    }
    let Some(Value::Array(a)) = get_mut(v, path) else { return };
    let has = a.iter().any(|x| x.as_str() == Some(member));
    let movement = matches!(path.last(), Some(Seg::Key(k)) if k == "movement");
    if has {
        a.retain(|x| x.as_str() != Some(member));
        if movement && member == "walk" {
            a.retain(|x| x.as_str() != Some("climb"));
        }
    } else {
        if movement && member == "fly" {
            a.clear();
        }
        if movement && member != "fly" {
            a.retain(|x| x.as_str() != Some("fly"));
        }
        if movement && member == "climb" && !a.iter().any(|x| x.as_str() == Some("walk")) {
            a.push(Value::String("walk".into()));
        }
        a.push(Value::String(member.into()));
    }
}

fn table(pairs: &[(&str, Value)]) -> Value {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v.clone());
    }
    Value::Table(m)
}

fn f(x: f64) -> Value {
    Value::Float(x)
}

fn s(x: &str) -> Value {
    Value::String(x.into())
}

/// A new basic attack.
pub fn new_attack() -> Value {
    table(&[("type", s("ranged")), ("damage", f(6.0)), ("cooldown", f(1.0)), ("range", f(4.0)), ("targets", s("ground"))])
}

/// New on-hit effects, by kind.
pub fn new_effect(kind: &str) -> Value {
    match kind {
        "poison" => table(&[("kind", s("poison")), ("damage", f(20.0)), ("duration", f(5.0))]),
        "lifelink" => table(&[("kind", s("lifelink")), ("percent", f(20.0))]),
        "slow" => table(&[("kind", s("slow")), ("move_percent", f(30.0)), ("attack_percent", f(30.0)), ("duration", f(3.0))]),
        _ => table(&[("kind", s("weaken")), ("defense_percent", f(10.0)), ("attack_percent", f(10.0)), ("duration", f(5.0)), ("max_stacks", Value::Integer(3))]),
    }
}

/// What a kind of item is, for the order of its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Unit,
    Building,
    Research,
}

const UNIT_ORDER: &[&str] = &[
    "name", "cost", "supply", "build_time", "health", "health_regen", "defenses", "speed", "movement", "sight", "sprite", "supply_provided", "start_count", "lifetime", "mana", "attack", "ability",
];
const BUILDING_ORDER: &[&str] = &[
    "name", "sprite", "cost", "hp", "health_regen", "size", "sight", "supply_provided", "dropoff", "on_node", "collection_speed", "placement", "detection", "production_slots", "start_count", "attack",
];
const RESEARCH_ORDER: &[&str] = &["name", "cost", "time", "levels", "cost_per_level", "effects"];
const ATTACK_ORDER: &[&str] = &["type", "damage", "cooldown", "range", "min_range", "targets", "area", "effects"];

/// Fills in what the data leaves out when it's the default, so it can be shown
/// and changed: zero regeneration, no units at the start, and so on.
pub fn with_defaults(mut v: Value, kind: ItemKind) -> Value {
    let Value::Table(t) = &mut v else { return v };
    let zero = |t: &mut Map<String, Value>, k: &str| {
        t.entry(k.to_string()).or_insert(Value::Float(0.0));
    };
    match kind {
        ItemKind::Unit => {
            zero(t, "health_regen");
            zero(t, "supply_provided");
            t.entry("start_count").or_insert(Value::Integer(0));
            t.entry("movement").or_insert(Value::Array(Vec::new()));
            if let Some(Value::Array(attacks)) = t.get_mut("attack") {
                for a in attacks.iter_mut().filter_map(Value::as_table_mut) {
                    zero(a, "min_range");
                }
            }
        }
        ItemKind::Building => {
            t.entry("sprite").or_insert(s("none"));
            zero(t, "health_regen");
            zero(t, "supply_provided");
            t.entry("start_count").or_insert(Value::Integer(0));
            t.entry("production_slots").or_insert(Value::Integer(1));
            t.entry("collection_speed").or_insert(Value::Float(1.0));
            t.entry("placement").or_insert(s("land"));
            t.entry("detection").or_insert(Value::Boolean(false));
            t.entry("dropoff").or_insert(Value::Array(Vec::new()));
            t.entry("on_node").or_insert(s("none"));
            if let Some(Value::Array(attacks)) = t.get_mut("attack") {
                for a in attacks.iter_mut().filter_map(Value::as_table_mut) {
                    zero(a, "min_range");
                }
            }
        }
        ItemKind::Research => {
            t.entry("levels").or_insert(Value::Integer(1));
            t.entry("cost_per_level").or_insert(table(&[("matter", Value::Integer(0)), ("energy", Value::Integer(0))]));
        }
    }
    // Costs show both resources.
    for k in ["cost", "cost_per_level"] {
        if let Some(Value::Table(c)) = t.get_mut(k) {
            c.entry("matter").or_insert(Value::Integer(0));
            c.entry("energy").or_insert(Value::Integer(0));
        }
    }
    v
}

/// Takes back out what `with_defaults` put in that the data can't read.
pub fn without_sentinels(mut v: Value) -> Value {
    if let Value::Table(t) = &mut v {
        for key in ["on_node", "sprite"] {
            if t.get(key).and_then(Value::as_str) == Some("none") {
                t.remove(key);
            }
        }
    }
    v
}

fn num_of(v: &Value) -> Option<f64> {
    v.as_float().or(v.as_integer().map(|i| i as f64))
}

fn get_num(t: &Map<String, Value>, k: &str) -> Option<f64> {
    t.get(k).and_then(num_of)
}

fn words(t: &Map<String, Value>, k: &str) -> Vec<String> {
    t.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Whether an ability needs its unit to have mana.
fn needs_mana(ab: &Value) -> f64 {
    let cost = ab.get("mana_cost").and_then(num_of).unwrap_or(0.0);
    if ab.get("kind").and_then(Value::as_str) == Some("heal") { cost.max(1.0) } else { cost }
}

/// Keeps an item to the rules the game checks, after a change (Henry,
/// 2026-12-07: "we should make invalid states like this unrepresentable"). What
/// depends on something follows it: a one-per-node gatherer has no number per
/// node, an area attack is special damage, a ground unit's melee hits ground,
/// and so on. `before` is the item before the change, to tell which way a
/// pair that must agree (speed and movement) was changed; `still` is whether
/// the item is a unit that may stand still (`Faction::may_stand_still`).
pub fn normalize(before: &Value, v: &mut Value, kind: ItemKind, still: bool) {
    let Value::Table(t) = v else { return };
    if kind == ItemKind::Research {
        return; // its numbers' own limits are enough
    }
    if kind == ItemKind::Unit {
        // A unit walks or flies, one or the other, at the least speed or more
        // (Henry, 2026-12-18). Only a form that may stand still can be without
        // either, and then its speed is 0: speed and movement agree.
        let speed_before = before.get("speed").and_then(num_of).unwrap_or(0.0);
        let moved_before = before.get("movement").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
        let speed = get_num(t, "speed").unwrap_or(0.0);
        let moves = !words(t, "movement").is_empty();
        let least = autorts_sim::data::MIN_SPEED;
        if still {
            if speed == 0.0 && speed_before > 0.0 {
                t.insert("movement".into(), Value::Array(Vec::new()));
            } else if !moves && moved_before {
                t.insert("speed".into(), f(0.0));
            } else if moves && speed == 0.0 {
                t.insert("speed".into(), f(2.0));
            } else if !moves && speed > 0.0 {
                t.insert("movement".into(), Value::Array(vec![s("walk")]));
            }
            // Under the least, it goes on down to standing still or up to the least.
            let speed = get_num(t, "speed").unwrap_or(0.0);
            if speed > 0.0 && speed < least {
                if speed < speed_before {
                    t.insert("speed".into(), f(0.0));
                    t.insert("movement".into(), Value::Array(Vec::new()));
                } else {
                    t.insert("speed".into(), f(least));
                }
            }
        } else {
            // Unticking the one that's on leaves it on.
            let ws = words(t, "movement");
            if !ws.iter().any(|m| m == "walk" || m == "fly") {
                let back = before.get("movement").cloned().filter(|m| m.as_array().is_some_and(|a| a.iter().any(|x| matches!(x.as_str(), Some("walk" | "fly")))));
                t.insert("movement".into(), back.unwrap_or_else(|| Value::Array(vec![s("walk")])));
            }
            t.insert("speed".into(), f(speed.max(least)));
        }
        // Mana: enough for its abilities, and starting mana within the most.
        let need = t.get("ability").and_then(Value::as_array).map_or(0.0, |a| a.iter().map(needs_mana).fold(0.0, f64::max));
        if need > 0.0 && !t.contains_key("mana") {
            t.insert("mana".into(), table(&[("start", f(50.0)), ("max", f(need.max(200.0))), ("regen", f(0.56))]));
        }
        if let Some(Value::Table(m)) = t.get_mut("mana") {
            let max = get_num(m, "max").unwrap_or(1.0).max(need).max(1.0);
            let start = get_num(m, "start").unwrap_or(0.0).min(max);
            m.insert("max".into(), f(max));
            m.insert("start".into(), f(start));
        }
        // Stim costs less health than the unit has.
        let health = get_num(t, "health").unwrap_or(1.0);
        if let Some(Value::Array(abs)) = t.get_mut("ability") {
            for ab in abs.iter_mut().filter_map(Value::as_table_mut) {
                match ab.get("kind").and_then(Value::as_str) {
                    Some("buff") => normalize_buff(ab),
                    Some("stim" | "enhanced_attack") => {
                        let hc = get_num(ab, "health_cost").unwrap_or(0.0);
                        if hc >= health {
                            ab.insert("health_cost".into(), f((health - 1.0).max(0.0)));
                        }
                        // An enhanced attack adds something.
                        let plain = get_num(ab, "damage_percent").unwrap_or(0.0) == 0.0 && ab.get("effects").and_then(Value::as_array).is_none_or(|e| e.is_empty());
                        if plain && ab.get("kind").and_then(Value::as_str) == Some("enhanced_attack") {
                            ab.insert("damage_percent".into(), f(5.0));
                        }
                    }
                    Some("gather") => normalize_gather(ab),
                    _ => {}
                }
            }
        }
    }
    // (After movement has settled.)
    let flies = kind == ItemKind::Unit && words(t, "movement").iter().any(|m| m == "fly");
    // Its sprite moves as it does: the one it's drawn as, its flying twin for a flier, or
    // failing that the 1x1 beetle's.
    if kind == ItemKind::Unit {
        let cur = t.get("sprite").and_then(Value::as_str).unwrap_or(autorts_sim::art::DEFAULT);
        t.insert("sprite".into(), s(&autorts_sim::art::form(cur, flies).name));
    }
    if kind == ItemKind::Building {
        // Adding the first weapon or removing the last switches the set of usable pictures.
        let armed = |attacks: Option<&Value>| attacks.and_then(Value::as_array).is_some_and(|a| !a.is_empty());
        if armed(before.get("attack")) != armed(t.get("attack")) {
            t.remove("sprite");
        }
    }
    if let Some(Value::Array(attacks)) = t.get_mut("attack") {
        for a in attacks.iter_mut().filter_map(Value::as_table_mut) {
            normalize_attack(a, flies);
        }
    }
}

/// A gatherer carries back an amount per trip, or gathers at a rate; one per
/// node has no number per node.
fn normalize_gather(ab: &mut Map<String, Value>) {
    match ab.get("deposit").and_then(Value::as_str) {
        Some("instant") => {
            ab.remove("amount");
            ab.remove("time");
            ab.entry("rate").or_insert(f(1.0));
        }
        _ => {
            ab.remove("rate");
            ab.entry("amount").or_insert(f(8.0));
            ab.entry("time").or_insert(f(3.0));
        }
    }
    if ab.get("sharing").and_then(Value::as_str) != Some("multiples_ok") {
        ab.remove("max_per_node");
    }
}

/// A buff has the numbers its kind of target uses, and raises something.
fn normalize_buff(ab: &mut Map<String, Value>) {
    let on = ab.get("on").and_then(Value::as_str).unwrap_or("self").to_string();
    let used = buff_keys(&on);
    for k in ["mana_cost", "range", "radius", "duration", "cooldown"] {
        if !used.contains(&k) {
            ab.remove(k);
        }
    }
    // (An area with no range is around its caster.)
    let least: &[(&str, f64)] = match on.as_str() {
        "aura" => &[("radius", 3.0)],
        "area" => &[("radius", 3.0), ("duration", 10.0), ("cooldown", 1.0)],
        "ally" => &[("range", 5.0), ("duration", 10.0), ("cooldown", 1.0)],
        _ => &[("duration", 10.0), ("cooldown", 1.0)],
    };
    for (k, v) in least {
        if get_num(ab, k).unwrap_or(0.0) <= 0.0 {
            ab.insert(k.to_string(), f(*v));
        }
    }
    if let Some(Value::Table(r)) = ab.get_mut("raises")
        && r.values().all(|v| num_of(v).unwrap_or(0.0) == 0.0)
    {
        r.insert("damage_percent".into(), f(5.0));
    }
}

/// The numbers a buff on each kind of target has besides what it raises.
fn buff_keys(on: &str) -> &'static [&'static str] {
    match on {
        "aura" => &["radius"],
        "area" => &["mana_cost", "range", "radius", "duration", "cooldown"],
        "ally" => &["mana_cost", "range", "duration", "cooldown"],
        _ => &["mana_cost", "duration", "cooldown"],
    }
}

fn normalize_attack(a: &mut Map<String, Value>, flies: bool) {
    // Area attacks are special damage.
    if let Some(Value::Table(area)) = a.get_mut("area") {
        let falls_off = matches!(area.get("shape").and_then(Value::as_str), Some("splash" | "cone"));
        let radius = get_num(area, "radius").unwrap_or(1.0);
        match get_num(area, "full_radius") {
            Some(_) if !falls_off => {
                area.remove("full_radius");
            }
            Some(full) if full > radius => {
                area.insert("full_radius".into(), f(radius));
            }
            _ => {}
        }
        a.insert("type".into(), s("special"));
    }
    // The minimum range is under the range, and melee has none; melee
    // reaches as far as all melee does (Henry, 2026-12-09).
    let range = get_num(a, "range").unwrap_or(1.0);
    if a.get("type").and_then(Value::as_str) == Some("melee") {
        a.insert("min_range".into(), f(0.0));
        a.insert("range".into(), f(autorts_sim::data::MELEE_RANGE));
    } else if get_num(a, "min_range").unwrap_or(0.0) >= range {
        a.insert("min_range".into(), f((range - 0.25).max(0.0)));
    }
    // A ground unit's melee hits ground; a flier's, fliers.
    if a.get("type").and_then(Value::as_str) == Some("melee") {
        a.insert("targets".into(), s(if flies { "air" } else { "ground" }));
    }
    // A slow slows something.
    if let Some(Value::Array(effects)) = a.get_mut("effects") {
        for e in effects.iter_mut().filter_map(Value::as_table_mut) {
            if e.get("kind").and_then(Value::as_str) == Some("slow") && get_num(e, "move_percent") == Some(0.0) && get_num(e, "attack_percent") == Some(0.0) {
                e.insert("move_percent".into(), f(1.0));
            }
        }
    }
}

fn sorted_keys<'a>(t: &'a Map<String, Value>, order: &[&str]) -> Vec<&'a String> {
    let mut keys: Vec<&String> = t.keys().filter(|k| !hidden(k)).collect();
    keys.sort_by_key(|k| order.iter().position(|o| o == k).unwrap_or(order.len()));
    keys
}

/// The rows for an item's value. `research_ids` and `building_ids` are what an
/// ability's research and gathering building can be set to; `unit_ids`, what it
/// can summon.
pub struct Context<'a> {
    pub research_ids: &'a [(String, String)],
    pub building_ids: &'a [(String, String)],
    pub unit_ids: &'a [(String, String)],
    /// For a building: the name of the building it's upgraded from, whose
    /// size and placement it has, and whether it trains anything that one
    /// does.
    pub upgraded_from: Option<(String, bool)>,
    /// A template's socket (Henry, 2026-12-08): its wires and start count stay
    /// as they are, so what would change them isn't offered.
    pub sockets: bool,
}

pub fn rows(v: &Value, kind: ItemKind, cx: &Context) -> Vec<Row> {
    let mut out = Vec::new();
    let Value::Table(t) = v else { return out };
    let order = match kind {
        ItemKind::Unit => UNIT_ORDER,
        ItemKind::Building => BUILDING_ORDER,
        ItemKind::Research => RESEARCH_ORDER,
    };
    let flies = kind == ItemKind::Unit && words(t, "movement").iter().any(|m| m == "fly");
    let mana_needed = t.get("ability").and_then(Value::as_array).is_some_and(|a| a.iter().any(|ab| needs_mana(ab) > 0.0));
    for k in sorted_keys(t, order) {
        let path = vec![key(k)];
        match (k.as_str(), &t[k]) {
            // Only for a building on a resource node.
            ("collection_speed", _) if t.get("on_node").and_then(Value::as_str).is_none_or(|n| n == "none") => {}
            // Only for a building that trains something (or keeps something to
            // train from the building it's upgraded from).
            ("production_slots", _) if !t.contains_key("trains") && !cx.upgraded_from.as_ref().is_some_and(|(_, trains)| *trains) => {}
            // An upgrade has the size and placement of what it's upgraded from.
            ("size" | "placement" | "on_node", _) if cx.upgraded_from.is_some() => {
                if k == "size" {
                    let from = cx.upgraded_from.as_ref().map_or(String::new(), |(n, _)| n.to_uppercase());
                    out.push(row(0, format!("SIZE AND PLACE: AS {from}"), Field::Note));
                }
            }
            ("collection_speed", _) if cx.upgraded_from.is_some() && t.get("on_node").and_then(Value::as_str).is_none_or(|n| n == "none") => {}
            // A socket's start count is the template's.
            ("start_count", x) if cx.sockets => {
                let n = x.as_integer().unwrap_or(0);
                if n > 0 {
                    out.push(row(0, format!("IN PLAY AT START: {n}"), Field::Note));
                }
            }
            ("attack", Value::Array(a)) => {
                for (i, at) in a.iter().enumerate() {
                    let p = vec![key("attack"), Seg::Index(i)];
                    out.push(row(0, format!("ATTACK {}", i + 1), Field::Header { remove: Some(p.clone()) }));
                    attack_rows(&mut out, at, &p, 1, flies);
                }
            }
            ("ability", Value::Array(a)) => {
                for (i, ab) in a.iter().enumerate() {
                    let p = vec![key("ability"), Seg::Index(i)];
                    let kind = ab.get("kind").and_then(Value::as_str).unwrap_or("").replace('_', " ").to_uppercase();
                    // In a socket, an ability that carries a wire stays.
                    let remove = (!(cx.sockets && carries_a_wire(ab))).then(|| p.clone());
                    out.push(row(0, kind, Field::Header { remove }));
                    ability_rows(&mut out, ab, &p, cx);
                }
            }
            ("effects", Value::Array(a)) if kind == ItemKind::Research => {
                for (i, e) in a.iter().enumerate() {
                    let p = vec![key("effects"), Seg::Index(i)];
                    // In a socket, an effect on units is a wire, and stays.
                    let wired = e.get("units").and_then(Value::as_array).is_some_and(|u| !u.is_empty());
                    let remove = (!(cx.sockets && wired)).then(|| p.clone());
                    out.push(row(0, format!("EFFECT {}", i + 1), Field::Header { remove }));
                    plain_rows(&mut out, e, &p, 1, &["stat", "add"]);
                }
            }
            ("mana", Value::Table(_)) => {
                // Not taken away while an ability needs it.
                out.push(row(0, "MANA", Field::Header { remove: (!mana_needed).then(|| path.clone()) }));
                plain_rows(&mut out, &t[k], &path, 1, &["start", "max", "regen"]);
            }
            ("cost" | "cost_per_level" | "defenses", Value::Table(_)) => {
                out.push(row(0, if k == "defenses" { "DEFENSES (%)".to_string() } else { label(k) }, Field::Header { remove: None }));
                plain_rows(&mut out, &t[k], &path, 1, &["matter", "energy", "melee", "ranged", "special"]);
            }
            ("sprite", Value::String(cur)) if kind == ItemKind::Building => {
                let armed = t.get("attack").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
                let choices = crate::unit_art::buildings::sprite_names(armed);
                let options: Vec<_> = std::iter::once("none").chain(choices).map(str::to_owned).collect();
                let current = options.iter().position(|o| o == cur).unwrap_or(0);
                out.push(row(0, "SPRITE", Field::Choice { path, options, current }));
                for (key_name, title) in [("skin", "COLOR 1"), ("skin2", "COLOR 2")] {
                    let cur = t.get(key_name).and_then(Value::as_str).unwrap_or("none");
                    let options: Vec<_> = std::iter::once("none").chain(crate::colors::SKINS.iter().map(|s| s.0))
                        .map(str::to_owned).collect();
                    let current = options.iter().position(|o| o == cur).unwrap_or(0);
                    out.push(row(0, title, Field::Choice { path: vec![key(key_name)], options, current }));
                }
            }
            // Its sprite, among those that move as it does; its circle comes with it (Henry,
            // 2026-12-11).
            ("sprite", Value::String(cur)) if kind == ItemKind::Unit => {
                let now = autorts_sim::art::form(cur, flies);
                let options: Vec<String> = autorts_sim::art::forms().iter().filter(|f| f.air == flies).map(|f| f.name.clone()).collect();
                let current = options.iter().position(|o| *o == now.name).unwrap_or(0);
                out.push(row(0, "SPRITE", Field::Choice { path: path.clone(), options, current }));
                out.push(row(1, format!("RADIUS: {} PX (FROM THE SPRITE)", now.radius), Field::Note));
            }
            ("size", Value::Array(a)) => {
                for (i, side) in ["WIDTH (TILES)", "HEIGHT (TILES)"].iter().enumerate() {
                    let value = a.get(i).and_then(Value::as_integer).unwrap_or(1) as f64;
                    out.push(row(0, *side, Field::Number { path: vec![key("size"), Seg::Index(i)], spec: int(1.0, 1.0, 8.0), value }));
                }
            }
            ("movement", Value::Array(a)) => {
                // No swimming in v1 of the game (Henry, 2026-12-18).
                for m in ["walk", "climb", "fly"] {
                    let on = a.iter().any(|x| x.as_str() == Some(m));
                    out.push(row(0, m.to_uppercase(), Field::Member { path: path.clone(), member: m.into(), on }));
                }
            }
            ("dropoff", Value::Array(a)) => {
                for m in ["matter", "energy"] {
                    let on = a.iter().any(|x| x.as_str() == Some(m));
                    out.push(row(0, format!("DROP-OFF FOR {}", m.to_uppercase()), Field::Member { path: path.clone(), member: m.into(), on }));
                }
            }
            _ => leaf(&mut out, k, &t[k], &path, 0),
        }
    }
    // What can be added.
    match kind {
        ItemKind::Unit => {
            if !t.contains_key("mana") {
                let mana = table(&[("start", f(50.0)), ("max", f(200.0)), ("regen", f(0.56))]);
                out.push(row(0, "", Field::Button(Act::Put(vec![key("mana")], mana))));
            }
            out.push(row(0, "", Field::Button(Act::Push(vec![key("attack")], new_attack()))));
            out.push(row(0, "", Field::Button(Act::ChooseAbility)));
        }
        ItemKind::Building => {
            out.push(row(0, "", Field::Button(Act::Push(vec![key("attack")], new_attack()))));
            if !cx.sockets {
                out.push(row(0, "", Field::Button(Act::AddResearch)));
                out.push(row(0, "", Field::Button(Act::AddUpgrade)));
            }
        }
        ItemKind::Research => {
            let units = t.get("effects").and_then(Value::as_array).and_then(|a| a.first()).and_then(|e| e.get("units")).cloned().unwrap_or(Value::Array(Vec::new()));
            let effect = table(&[("units", units), ("stat", s("damage")), ("add", f(1.0))]);
            out.push(row(0, "", Field::Button(Act::Push(vec![key("effects")], effect))));
        }
    }
    out
}

/// A button's label.
pub fn act_label(a: &Act) -> String {
    match a {
        Act::Push(p, v) => match p.last() {
            Some(Seg::Key(k)) if k == "attack" => "+ ATTACK".into(),
            Some(Seg::Key(k)) if k == "effects" && v.get("stat").is_some() => "+ EFFECT".into(),
            Some(Seg::Key(k)) if k == "effects" => format!("+ {} ON HIT", v.get("kind").and_then(Value::as_str).unwrap_or("").to_uppercase()),
            _ => "+".into(),
        },
        Act::Put(p, _) => match p.last() {
            Some(Seg::Key(k)) if k == "mana" => "+ MANA".into(),
            Some(Seg::Key(k)) if k == "area" => "+ AREA DAMAGE".into(),
            _ => "+".into(),
        },
        Act::Remove(_) => "X".into(),
        Act::ChooseAbility => "+ ABILITY".into(),
        Act::AddResearch => "+ RESEARCH".into(),
        Act::AddUpgrade => "+ UPGRADE".into(),
    }
}

fn attack_rows(out: &mut Vec<Row>, v: &Value, p: &Path, indent: i32, flies: bool) {
    let Value::Table(t) = v else { return };
    let fixed = |path: &Path, lbl: &str, only: &str| row(indent, lbl, Field::Choice { path: path.clone(), options: vec![only.to_string()], current: 0 });
    for k in sorted_keys(t, ATTACK_ORDER) {
        let mut path = p.clone();
        path.push(key(k));
        match (k.as_str(), &t[k]) {
            // An area attack is special damage.
            ("type", _) if t.contains_key("area") => out.push(fixed(&path, &label(k), "special")),
            // A ground unit's melee hits ground; a flier's, fliers.
            ("targets", _) if t.get("type").and_then(Value::as_str) == Some("melee") => out.push(fixed(&path, &label(k), if flies { "air" } else { "ground" })),
            ("min_range", _) if t.get("type").and_then(Value::as_str) == Some("melee") => {}
            // Melee reaches as far as all melee does (Henry, 2026-12-09).
            ("range", _) if t.get("type").and_then(Value::as_str) == Some("melee") => out.push(row(indent, format!("RANGE: {} (MELEE)", autorts_sim::data::MELEE_RANGE), Field::Note)),
            ("area", Value::Table(area)) => {
                out.push(row(indent, "AREA DAMAGE", Field::Header { remove: Some(path.clone()) }));
                // Only splash and cones fall off from a full-damage radius.
                let falls_off = matches!(area.get("shape").and_then(Value::as_str), Some("splash" | "cone"));
                let keys: Vec<&str> = if falls_off { vec!["shape", "radius", "full_radius"] } else { vec!["shape", "radius"] };
                for k2 in keys {
                    if let Some(x) = area.get(k2) {
                        let mut ap = path.clone();
                        ap.push(key(k2));
                        leaf(out, k2, x, &ap, indent + 1);
                    }
                }
                if falls_off && area.get("full_radius").is_none() {
                    let mut fr = path.clone();
                    fr.push(key("full_radius"));
                    out.push(row(indent + 1, label("full_radius"), Field::Number { path: fr, spec: spec("full_radius").unwrap(), value: 0.0 }));
                }
            }
            ("effects", e @ Value::Array(_)) => effect_rows(out, e, &path, indent),
            _ => leaf(out, k, &t[k], &path, indent),
        }
    }
    if !t.contains_key("area") {
        let area = table(&[("shape", s("splash")), ("radius", f(1.0))]);
        let mut ap = p.clone();
        ap.push(key("area"));
        out.push(row(indent, "", Field::Button(Act::Put(ap, area))));
    }
    let mut ep = p.clone();
    ep.push(key("effects"));
    for kind in ["poison", "slow", "weaken", "lifelink"] {
        out.push(row(indent, "", Field::Button(Act::Push(ep.clone(), new_effect(kind)))));
    }
}

/// What an attack puts on what it hits, and a button for each more it could.
fn effect_rows(out: &mut Vec<Row>, effects: &Value, p: &Path, indent: i32) {
    for (i, e) in effects.as_array().into_iter().flatten().enumerate() {
        let mut ep = p.clone();
        ep.push(Seg::Index(i));
        let kind = e.get("kind").and_then(Value::as_str).unwrap_or("").to_uppercase();
        out.push(row(indent, format!("ON HIT: {kind}"), Field::Header { remove: Some(ep.clone()) }));
        plain_rows(out, e, &ep, indent + 1, &[]);
    }
}

fn ability_rows(out: &mut Vec<Row>, v: &Value, p: &Path, cx: &Context) {
    let Value::Table(t) = v else { return };
    let kind = t.get("kind").and_then(Value::as_str).unwrap_or("");
    // What the data leaves out when it's nothing, so it can be shown and changed.
    let mut t = t.clone();
    let on = t.get("on").and_then(Value::as_str).unwrap_or("self").to_string();
    let missing: &[&str] = match kind {
        "buff" => buff_keys(&on),
        "enhanced_attack" => &["mana_cost", "health_cost", "damage_percent"],
        _ => &[],
    };
    for k in missing {
        t.entry(k.to_string()).or_insert(f(0.0));
    }
    if kind == "mana_burn" {
        t.entry("damage_per_mana").or_insert(f(1.0));
    }
    let t = &t;
    for k in sorted_keys(t, &["name", "on", "raises", "mana_cost", "health_cost", "damage_percent"]) {
        let mut path = p.clone();
        path.push(key(k));
        match (k.as_str(), &t[k]) {
            ("summons", Value::Table(sm)) => {
                let mut up = path.clone();
                up.push(key("unit"));
                let current = sm.get("unit").and_then(Value::as_str).unwrap_or("");
                if cx.sockets {
                    out.push(row(1, format!("SUMMONS {}", name_in(cx.unit_ids, current)), Field::Note));
                } else {
                    out.push(choice_of(1, "SUMMONS", up, cx.unit_ids, current, false));
                }
                let mut cp = path.clone();
                cp.push(key("count"));
                let value = sm.get("count").and_then(Value::as_integer).unwrap_or(1) as f64;
                out.push(row(1, "HOW MANY", Field::Number { path: cp, spec: spec("count").unwrap(), value }));
            }
            // (Its own row, below, whether it's set or not.)
            ("inside", _) => {}
            ("effects", e) if kind == "enhanced_attack" => effect_rows(out, e, &path, 1),
            // Every number it could raise.
            ("raises", r) => {
                out.push(row(1, "RAISES", Field::Header { remove: None }));
                for k in ["damage_percent", "attack_speed_percent", "move_speed_percent", "attack_range", "melee_defense", "ranged_defense", "special_defense", "health_regen"] {
                    let mut rp = path.clone();
                    rp.push(key(k));
                    leaf(out, k, r.get(k).unwrap_or(&f(0.0)), &rp, 2);
                }
            }
            // (None: around its caster.)
            ("range", v) if kind == "buff" && on == "area" => {
                let spec = opt(spec("range").unwrap());
                out.push(row(1, label("range"), Field::Number { path, spec, value: num_of(v).unwrap_or(0.0) }));
            }
            _ => leaf(out, k, &t[k], &path, 1),
        }
        // Several to a node: how many at most (none: no limit).
        if kind == "gather" && k == "sharing" && t[k].as_str() == Some("multiples_ok") && !t.contains_key("max_per_node") {
            let mut mp = p.clone();
            mp.push(key("max_per_node"));
            out.push(row(1, label("max_per_node"), Field::Number { path: mp, spec: spec("max_per_node").unwrap(), value: 0.0 }));
        }
    }
    if kind == "enhanced_attack" {
        let mut ep = p.clone();
        ep.push(key("effects"));
        for kind in ["poison", "slow", "weaken", "lifelink"] {
            out.push(row(1, "", Field::Button(Act::Push(ep.clone(), new_effect(kind)))));
        }
    }
    // Gathering inside its side's buildings on nodes, or at the node itself (Henry,
    // 2026-12-18: a collection type, with no wire).
    if kind == "gather" {
        let mut ip = p.clone();
        ip.push(key("inside"));
        let on = t.get("inside").and_then(Value::as_bool).unwrap_or(false);
        out.push(row(1, "GATHERS INSIDE", Field::Toggle { path: ip, on }));
    }
    // What a research gates can also be none.
    let mut rp = p.clone();
    rp.push(key("research"));
    let current = t.get("research").and_then(Value::as_str).unwrap_or("none");
    if cx.sockets {
        // (A socket's wires stay as they are.)
        if current != "none" {
            out.push(row(1, format!("UNLOCKED BY {}", name_in(cx.research_ids, current)), Field::Note));
        }
        return;
    }
    out.push(choice_of(1, "UNLOCKED BY", rp, cx.research_ids, current, true));
}

/// An id's name, upper case, from a list of ids with their names.
fn name_in(ids: &[(String, String)], id: &str) -> String {
    ids.iter().find(|(i, _)| i == id).map_or(id, |(_, n)| n.as_str()).to_uppercase()
}

/// Whether an ability (as a value) carries a wire: building, turning into a
/// unit, summoning one, or waiting on a research.
fn carries_a_wire(ab: &Value) -> bool {
    let kind = ab.get("kind").and_then(Value::as_str).unwrap_or("");
    ab.get("research").is_some() || kind == "build" || kind == "transform" || ab.get("summons").is_some()
}

/// A choice among ids, shown by name; with `none`, first comes NONE (the key
/// left out).
fn choice_of(indent: i32, lbl: &str, path: Path, ids: &[(String, String)], current: &str, none: bool) -> Row {
    let mut options: Vec<String> = Vec::new();
    if none {
        options.push("none".into());
    }
    options.extend(ids.iter().map(|(id, _)| id.clone()));
    let current = options.iter().position(|o| o == current).unwrap_or(0);
    row(indent, lbl, Field::Choice { path, options, current })
}

fn plain_rows(out: &mut Vec<Row>, v: &Value, p: &Path, indent: i32, order: &[&str]) {
    let Value::Table(t) = v else { return };
    for k in sorted_keys(t, order) {
        let mut path = p.clone();
        path.push(key(k));
        leaf(out, k, &t[k], &path, indent);
    }
}

fn leaf(out: &mut Vec<Row>, k: &str, v: &Value, path: &Path, indent: i32) {
    if let Some(opts) = choices(k) {
        let cur = v.as_str().unwrap_or("");
        let current = opts.iter().position(|o| *o == cur).unwrap_or(0);
        out.push(row(indent, label(k), Field::Choice { path: path.clone(), options: opts.iter().map(|o| o.to_string()).collect(), current }));
        return;
    }
    match v {
        Value::String(sv) => out.push(row(indent, label(k), Field::Text { path: path.clone(), value: sv.clone() })),
        Value::Boolean(b) => out.push(row(indent, label(k), Field::Toggle { path: path.clone(), on: *b })),
        Value::Integer(_) | Value::Float(_) => {
            let value = v.as_float().or(v.as_integer().map(|i| i as f64)).unwrap_or(0.0);
            let sp = spec(k).unwrap_or(num(1.0, -1e9, 1e9, 2));
            out.push(row(indent, label(k), Field::Number { path: path.clone(), spec: sp, value }));
        }
        Value::Table(_) => {
            out.push(row(indent, label(k), Field::Header { remove: None }));
            plain_rows(out, v, path, indent + 1, &[]);
        }
        _ => {}
    }
}

/// A choice's option as shown: ids by their names.
pub fn option_label(o: &str, names: &[(String, String)]) -> String {
    names.iter().find(|(id, _)| id == o).map_or_else(|| o.replace('_', " ").to_uppercase(), |(_, n)| n.to_uppercase())
}

/// A choice as shown: its option's label, but a sprite by its place among those it can be
/// ("5 OF 13"), its picture showing in the preview. Henry, 2026-12-18: "people should decide for
/// themselves what the sprite portrays, and something like "beetle2" is not very helpful".
pub fn choice_label(path: &Path, options: &[String], current: usize, names: &[(String, String)]) -> String {
    if matches!(path.as_slice(), [Seg::Key(k)] if k == "sprite") {
        if options[0] == "none" {
            return if current == 0 { "AUTO".into() } else { options[current].replace('_', " ").to_uppercase() };
        }
        return format!("{} OF {}", current + 1, options.len());
    }
    if matches!(path.as_slice(), [Seg::Key(k)] if k == "skin" || k == "skin2") {
        return if current == 0 { "AS DRAWN".into() } else { options[current].to_uppercase() };
    }
    option_label(&options[current], names)
}

/// A number as shown.
pub fn show_number(x: f64, spec: Spec) -> String {
    if spec.optional && x == 0.0 {
        return "NONE".into();
    }
    if spec.int || spec.decimals == 0 {
        return format!("{}", x.round() as i64);
    }
    let s = format!("{x:.*}", spec.decimals);
    // Trailing zeros off: 2.50 → 2.5, 3.00 → 3.
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::data::{Faction, Unit};
    use autorts_sim::test_factions::TERRAN_TOML;

    fn cx() -> Context<'static> {
        Context { research_ids: &[], building_ids: &[], unit_ids: &[], upgraded_from: None, sockets: false }
    }

    #[test]
    fn a_marine_becomes_rows_and_back() {
        let f = Faction::parse(TERRAN_TOML).unwrap();
        let m = f.unit("marine").unwrap();
        let v = with_defaults(Value::try_from(m).unwrap(), ItemKind::Unit);
        let rs = rows(&v, ItemKind::Unit, &cx());
        let health = rs.iter().find(|r| r.label == "HEALTH").unwrap();
        let Field::Number { path, spec, value } = &health.field else { panic!() };
        assert_eq!(*value, 40.0);
        let mut v2 = v.clone();
        set_number(&mut v2, path, *spec, 55.0);
        let back: Unit = without_sentinels(v2).try_into().unwrap();
        assert_eq!(back.health, 55.0);
        assert!(rs.iter().any(|r| r.label == "WALK" && matches!(r.field, Field::Member { on: true, .. })));
        assert!(rs.iter().any(|r| r.field == Field::Button(Act::ChooseAbility)));
    }

    #[test]
    fn every_building_and_unit_reads_back_with_its_defaults_filled_in() {
        for text in [TERRAN_TOML, autorts_sim::test_factions::ZERG_TOML] {
            let f = Faction::parse(text).unwrap();
            for u in &f.units {
                let v = without_sentinels(with_defaults(Value::try_from(u).unwrap(), ItemKind::Unit));
                let back: Unit = v.try_into().unwrap_or_else(|e| panic!("{}: {e}", u.id));
                assert_eq!(format!("{back:?}"), format!("{u:?}"));
            }
            for b in &f.buildings {
                let v = without_sentinels(with_defaults(Value::try_from(b).unwrap(), ItemKind::Building));
                let back: autorts_sim::data::Building = v.try_into().unwrap_or_else(|e| panic!("{}: {e}", b.id));
                assert_eq!(format!("{back:?}"), format!("{b:?}"));
                for r in &b.research {
                    let v = with_defaults(Value::try_from(r).unwrap(), ItemKind::Research);
                    let back: autorts_sim::data::Research = v.try_into().unwrap();
                    assert_eq!(format!("{back:?}"), format!("{r:?}"));
                }
            }
        }
    }

    /// Henry, 2026-12-09: "i don't think we want to allow people to change
    /// the range of melee attacks". A melee attack's range is a line of text,
    /// not a number, and an attack made melee reaches as far as melee does.
    #[test]
    fn a_melee_attacks_range_cant_be_changed() {
        let f = Faction::parse(autorts_sim::test_factions::ZERG_TOML).unwrap();
        let v = with_defaults(Value::try_from(f.unit("zergling").unwrap()).unwrap(), ItemKind::Unit);
        let rs = rows(&v, ItemKind::Unit, &cx());
        assert!(rs.iter().any(|r| r.label == "RANGE: 0.5 (MELEE)" && r.field == Field::Note));
        assert!(!rs.iter().any(|r| r.label == "RANGE" || r.label == "MIN RANGE"), "nothing to drag");
        // A Marine's gun made melee reaches 0.5, not its 4.
        let t = Faction::parse(TERRAN_TOML).unwrap();
        let before = with_defaults(Value::try_from(t.unit("marine").unwrap()).unwrap(), ItemKind::Unit);
        let mut v = before.clone();
        v["attack"][0]["type"] = s("melee");
        normalize(&before, &mut v, ItemKind::Unit, false);
        let back: Unit = without_sentinels(v).try_into().unwrap();
        assert_eq!(back.attacks[0].range, autorts_sim::data::MELEE_RANGE);
        // A ranged attack's range is still a number.
        let rs = rows(&before, ItemKind::Unit, &cx());
        assert!(rs.iter().any(|r| r.label == "RANGE" && matches!(r.field, Field::Number { .. })));
    }

    #[test]
    fn flying_stands_alone_and_climbing_needs_walking() {
        let mut v = table(&[("movement", Value::Array(vec![s("walk")]))]);
        let p = vec![key("movement")];
        toggle_member(&mut v, &p, "fly");
        assert_eq!(v["movement"], Value::Array(vec![s("fly")]));
        toggle_member(&mut v, &p, "climb");
        assert_eq!(v["movement"], Value::Array(vec![s("walk"), s("climb")]));
        toggle_member(&mut v, &p, "walk");
        assert_eq!(v["movement"], Value::Array(vec![]));
    }

    /// Henry, 2026-12-18: "there should be a (very low) minimum speed and walk or fly should
    /// always be selected, one or the other". A form that stands still (`still`) can still
    /// untick them, and stands at speed 0.
    #[test]
    fn a_unit_keeps_walking_or_flying_at_the_least_speed() {
        let p = vec![key("movement")];
        let walker = table(&[("speed", f(3.0)), ("movement", Value::Array(vec![s("walk"), s("climb")]))]);
        let mut v = walker.clone();
        toggle_member(&mut v, &p, "walk");
        normalize(&walker, &mut v, ItemKind::Unit, false);
        assert_eq!(v["movement"], walker["movement"], "unticking walk leaves it on");
        let before = v.clone();
        toggle_member(&mut v, &p, "fly");
        normalize(&before, &mut v, ItemKind::Unit, false);
        assert_eq!(v["movement"], Value::Array(vec![s("fly")]), "fly in walk's place");
        let before = v.clone();
        v["speed"] = f(0.0);
        normalize(&before, &mut v, ItemKind::Unit, false);
        assert_eq!(v["speed"], f(autorts_sim::data::MIN_SPEED));
        assert_eq!(v["movement"], Value::Array(vec![s("fly")]));
        // A form that stands still.
        let mut v = walker.clone();
        toggle_member(&mut v, &p, "walk");
        normalize(&walker, &mut v, ItemKind::Unit, true);
        assert_eq!((v["speed"].clone(), v["movement"].clone()), (f(0.0), Value::Array(vec![])));
        let before = table(&[("speed", f(0.25)), ("movement", Value::Array(vec![s("walk")]))]);
        let mut v = before.clone();
        v["speed"] = f(0.2);
        normalize(&before, &mut v, ItemKind::Unit, true);
        assert_eq!((v["speed"].clone(), v["movement"].clone()), (f(0.0), Value::Array(vec![])), "down from the least to standing still");
        let before = v.clone();
        v["speed"] = f(0.05);
        normalize(&before, &mut v, ItemKind::Unit, true);
        assert_eq!((v["speed"].clone(), v["movement"].clone()), (f(0.25), Value::Array(vec![s("walk")])), "up from standing still to the least");
    }

    #[test]
    fn numbers_keep_to_their_specs() {
        let mut v = table(&[("lifetime", f(10.0)), ("start_count", Value::Integer(1))]);
        set_number(&mut v, &[key("lifetime")], spec("lifetime").unwrap(), -3.0);
        assert!(v.get("lifetime").is_none(), "optional, so 0 takes it out");
        set_number(&mut v, &[key("start_count")], spec("start_count").unwrap(), 29.4);
        assert_eq!(v["start_count"], Value::Integer(20));
        assert_eq!(show_number(2.5, spec("speed").unwrap()), "2.5");
        assert_eq!(show_number(0.0, spec("lifetime").unwrap()), "NONE");
    }
}
