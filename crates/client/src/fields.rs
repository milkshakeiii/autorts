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
        "size" => int(1.0, 1.0, 4.0),
        "supply" => num(0.5, 0.0, 20.0, 1),
        "supply_provided" => num(1.0, 0.0, 100.0, 0),
        "build_time" => num(0.5, 0.5, 600.0, 1),
        "start_count" => int(1.0, 0.0, 20.0),
        "lifetime" => opt(num(1.0, 0.0, 600.0, 0)),
        "melee" | "ranged" | "special" => num(1.0, 0.0, 95.0, 0),
        "start" | "max" => num(5.0, 0.0, 1000.0, 0),
        "regen" => num(0.01, 0.0, 10.0, 2),
        "damage" => num(1.0, 0.0, 2000.0, 1),
        "cooldown" => num(0.05, 0.05, 120.0, 2),
        "range" => num(0.25, 0.0, 20.0, 2),
        "min_range" => num(0.25, 0.0, 20.0, 2),
        "radius" => num(0.25, 0.25, 10.0, 2),
        "full_radius" => opt(num(0.25, 0.0, 10.0, 2)),
        "duration" => num(0.5, 0.5, 300.0, 1),
        "move_percent" | "attack_percent" | "defense_percent" | "attack_speed_percent" | "move_speed_percent" | "percent" => num(1.0, 0.0, 100.0, 0),
        "max_stacks" => int(1.0, 1.0, 20.0),
        "mana_cost" => num(5.0, 0.0, 1000.0, 0),
        "health_cost" => num(1.0, 0.0, 1000.0, 0),
        "health_per_mana" => num(0.1, 0.1, 50.0, 1),
        "amount" => opt(num(1.0, 0.0, 500.0, 1)),
        "time" => opt(num(0.5, 0.0, 600.0, 1)),
        "rate" => opt(num(0.05, 0.0, 50.0, 2)),
        "max_per_node" => opt(int(1.0, 0.0, 20.0)),
        "absorbs" => num(10.0, 0.0, 5000.0, 0),
        "count" => int(1.0, 1.0, 20.0),
        "production_slots" => int(1.0, 1.0, 10.0),
        "collection_speed" => num(0.1, 0.1, 10.0, 1),
        "levels" => int(1.0, 1.0, 10.0),
        "add" => num(0.5, -100.0, 100.0, 1),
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
        _ => return None,
    })
}

/// Keys that are wires, or not for the panel.
fn hidden(key: &str) -> bool {
    matches!(key, "id" | "kind" | "note" | "cost_rule_exempt" | "trains" | "requires" | "buildings" | "into" | "units" | "modeled_on" | "layout" | "research")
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
    "name", "cost", "supply", "build_time", "health", "health_regen", "defenses", "speed", "movement", "sight", "size", "supply_provided", "start_count", "lifetime", "mana", "attack", "ability",
];
const BUILDING_ORDER: &[&str] = &[
    "name", "cost", "hp", "health_regen", "size", "sight", "supply_provided", "dropoff", "on_node", "collection_speed", "placement", "detection", "production_slots", "start_count", "attack",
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
    if let Value::Table(t) = &mut v
        && t.get("on_node").and_then(Value::as_str) == Some("none")
    {
        t.remove("on_node");
    }
    v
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
}

pub fn rows(v: &Value, kind: ItemKind, cx: &Context) -> Vec<Row> {
    let mut out = Vec::new();
    let Value::Table(t) = v else { return out };
    let order = match kind {
        ItemKind::Unit => UNIT_ORDER,
        ItemKind::Building => BUILDING_ORDER,
        ItemKind::Research => RESEARCH_ORDER,
    };
    for k in sorted_keys(t, order) {
        let path = vec![key(k)];
        match (k.as_str(), &t[k]) {
            ("attack", Value::Array(a)) => {
                for (i, at) in a.iter().enumerate() {
                    let p = vec![key("attack"), Seg::Index(i)];
                    out.push(row(0, format!("ATTACK {}", i + 1), Field::Header { remove: Some(p.clone()) }));
                    attack_rows(&mut out, at, &p, 1);
                }
            }
            ("ability", Value::Array(a)) => {
                for (i, ab) in a.iter().enumerate() {
                    let p = vec![key("ability"), Seg::Index(i)];
                    let kind = ab.get("kind").and_then(Value::as_str).unwrap_or("").replace('_', " ").to_uppercase();
                    out.push(row(0, kind, Field::Header { remove: Some(p.clone()) }));
                    ability_rows(&mut out, ab, &p, cx);
                }
            }
            ("effects", Value::Array(a)) if kind == ItemKind::Research => {
                for (i, e) in a.iter().enumerate() {
                    let p = vec![key("effects"), Seg::Index(i)];
                    out.push(row(0, format!("EFFECT {}", i + 1), Field::Header { remove: Some(p.clone()) }));
                    plain_rows(&mut out, e, &p, 1, &["stat", "add"]);
                }
            }
            ("mana", Value::Table(_)) => {
                out.push(row(0, "MANA", Field::Header { remove: Some(path.clone()) }));
                plain_rows(&mut out, &t[k], &path, 1, &["start", "max", "regen"]);
            }
            ("cost" | "cost_per_level" | "defenses", Value::Table(_)) => {
                out.push(row(0, if k == "defenses" { "DEFENSES (%)".to_string() } else { label(k) }, Field::Header { remove: None }));
                plain_rows(&mut out, &t[k], &path, 1, &["matter", "energy", "melee", "ranged", "special"]);
            }
            ("size", Value::Array(a)) => {
                for (i, side) in ["WIDTH (TILES)", "HEIGHT (TILES)"].iter().enumerate() {
                    let value = a.get(i).and_then(Value::as_integer).unwrap_or(1) as f64;
                    out.push(row(0, *side, Field::Number { path: vec![key("size"), Seg::Index(i)], spec: int(1.0, 1.0, 8.0), value }));
                }
            }
            ("movement", Value::Array(a)) => {
                for m in ["walk", "climb", "swim", "fly"] {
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
            out.push(row(0, "", Field::Button(Act::AddResearch)));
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
    }
}

fn attack_rows(out: &mut Vec<Row>, v: &Value, p: &Path, indent: i32) {
    let Value::Table(t) = v else { return };
    for k in sorted_keys(t, ATTACK_ORDER) {
        let mut path = p.clone();
        path.push(key(k));
        match (k.as_str(), &t[k]) {
            ("area", Value::Table(_)) => {
                out.push(row(indent, "AREA DAMAGE", Field::Header { remove: Some(path.clone()) }));
                plain_rows(out, &t[k], &path, indent + 1, &["shape", "radius", "full_radius"]);
                if t[k].get("full_radius").is_none() {
                    let mut fr = path.clone();
                    fr.push(key("full_radius"));
                    out.push(row(indent + 1, label("full_radius"), Field::Number { path: fr, spec: spec("full_radius").unwrap(), value: 0.0 }));
                }
            }
            ("effects", Value::Array(a)) => {
                for (i, e) in a.iter().enumerate() {
                    let mut ep = path.clone();
                    ep.push(Seg::Index(i));
                    let kind = e.get("kind").and_then(Value::as_str).unwrap_or("").to_uppercase();
                    out.push(row(indent, format!("ON HIT: {kind}"), Field::Header { remove: Some(ep.clone()) }));
                    plain_rows(out, e, &ep, indent + 1, &[]);
                }
            }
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
    for kind in ["poison", "slow", "weaken"] {
        out.push(row(indent, "", Field::Button(Act::Push(ep.clone(), new_effect(kind)))));
    }
}

fn ability_rows(out: &mut Vec<Row>, v: &Value, p: &Path, cx: &Context) {
    let Value::Table(t) = v else { return };
    let kind = t.get("kind").and_then(Value::as_str).unwrap_or("");
    for k in sorted_keys(t, &["name"]) {
        let mut path = p.clone();
        path.push(key(k));
        match (k.as_str(), &t[k]) {
            ("summons", Value::Table(sm)) => {
                let mut up = path.clone();
                up.push(key("unit"));
                let current = sm.get("unit").and_then(Value::as_str).unwrap_or("");
                out.push(choice_of(1, "SUMMONS", up, cx.unit_ids, current, false));
                let mut cp = path.clone();
                cp.push(key("count"));
                let value = sm.get("count").and_then(Value::as_integer).unwrap_or(1) as f64;
                out.push(row(1, "HOW MANY", Field::Number { path: cp, spec: spec("count").unwrap(), value }));
            }
            ("at", Value::String(b)) => out.push(choice_of(1, "GATHERS AT", path, cx.building_ids, b, true)),
            _ => leaf(out, k, &t[k], &path, 1),
        }
    }
    // What a research gates, and where gathering happens, can also be none.
    let mut rp = p.clone();
    rp.push(key("research"));
    let current = t.get("research").and_then(Value::as_str).unwrap_or("none");
    out.push(choice_of(1, "UNLOCKED BY", rp, cx.research_ids, current, true));
    if kind == "gather" && !t.contains_key("at") {
        let mut ap = p.clone();
        ap.push(key("at"));
        out.push(choice_of(1, "GATHERS AT", ap, cx.building_ids, "none", true));
    }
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
    use autorts_sim::data::{Faction, TERRAN_TOML, Unit};

    fn cx() -> Context<'static> {
        Context { research_ids: &[], building_ids: &[], unit_ids: &[] }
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
        for text in [TERRAN_TOML, autorts_sim::data::ZERG_TOML] {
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

    #[test]
    fn numbers_keep_to_their_specs() {
        let mut v = table(&[("lifetime", f(10.0)), ("size", Value::Integer(1))]);
        set_number(&mut v, &[key("lifetime")], spec("lifetime").unwrap(), -3.0);
        assert!(v.get("lifetime").is_none(), "optional, so 0 takes it out");
        set_number(&mut v, &[key("size")], spec("size").unwrap(), 9.4);
        assert_eq!(v["size"], Value::Integer(4));
        assert_eq!(show_number(2.5, spec("speed").unwrap()), "2.5");
        assert_eq!(show_number(0.0, spec("lifetime").unwrap()), "NONE");
    }
}
