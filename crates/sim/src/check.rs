//! The data checker: finds mistakes in a faction before the game ever runs it.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::data::{
    Ability, Attack, AttackType, BuffOn, Deposit, Effect, Faction, Movement, Rules, Sharing, Targets, Unit,
};

/// The most an ability can raise a number by, percent.
const MOST_RAISE: f64 = 300.0;

/// What kind of mistake a problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Two things share an id.
    Duplicate,
    /// A wire (trains, requires, builds, turns into, summons, research, gathers at)
    /// points at something that doesn't exist.
    BrokenWire,
    /// Something whose prerequisites can never all be met from the starting units
    /// and buildings.
    NeverAvailable,
    /// A unit that no building trains, nothing turns into, nothing summons, and
    /// that isn't there at the start.
    NotMadeAnywhere,
    /// A number outside what makes sense, like a spell costing more mana than the
    /// unit can hold.
    OutOfRange,
    /// A cost that disagrees with Henry's cost rule.
    CostRule,
    /// A broken game rule, like a melee attack that hits fliers.
    Rule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub kind: Kind,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.message)
    }
}

struct Report(Vec<Problem>);

impl Report {
    fn add(&mut self, kind: Kind, message: String) {
        self.0.push(Problem { kind, message });
    }
    /// Reports a number that must be positive.
    fn positive(&mut self, what: &str, v: f64) {
        if v.is_nan() || v <= 0.0 {
            self.add(Kind::OutOfRange, format!("{what} is {v}; it must be more than 0"));
        }
    }
    fn non_negative(&mut self, what: &str, v: f64) {
        if v.is_nan() || v < 0.0 {
            self.add(Kind::OutOfRange, format!("{what} is {v}; it can't be negative"));
        }
    }
    fn percent(&mut self, what: &str, v: f64) {
        if v.is_nan() || !(0.0..=100.0).contains(&v) {
            self.add(Kind::OutOfRange, format!("{what} is {v}%; it must be from 0 to 100"));
        }
    }
}

/// The energy Henry's cost rule expects for a unit, or None if the rule doesn't
/// apply to it (it costs nothing, or it's exempt).
pub fn expected_energy(unit: &Unit, rules: &Rules) -> Option<u32> {
    let total = unit.cost.total();
    if total == 0 || unit.cost_rule_exempt.is_some() {
        return None;
    }
    let r = &rules.cost_rule;
    let n = unit.abilities.iter().filter(|a| !a.is_worker_ability() && a.research().is_none()).count()
        + unit.attacks.iter().map(|a| a.area.is_some() as usize + a.effects.len()).sum::<usize>();
    let pct = (r.percent_per_ability * n as u32).min(r.max_percent);
    // floor(total × pct/100 ÷ round_to + ½) × round_to, in whole numbers.
    let step = r.round_to.max(1);
    let (total, pct, step) = (total as u64, pct as u64, step as u64);
    Some(((total * pct + 50 * step) / (100 * step) * step).min(u32::MAX as u64) as u32)
}

/// Checks one faction against the shared rules. An empty list means it's sound.
pub fn check_faction(f: &Faction, rules: &Rules) -> Vec<Problem> {
    let mut rep = Report(Vec::new());
    let name = &f.faction.name;

    // ---- Ids ----
    let mut seen = HashSet::new();
    for id in f.units.iter().map(|u| &u.id).chain(f.buildings.iter().map(|b| &b.id)) {
        if !seen.insert(id.as_str()) {
            rep.add(Kind::Duplicate, format!("{name}: two units or buildings share the id \"{id}\""));
        }
    }
    let unit_ids: HashSet<&str> = f.units.iter().map(|u| u.id.as_str()).collect();
    let building_ids: HashSet<&str> = f.buildings.iter().map(|b| b.id.as_str()).collect();
    let mut research_in: HashMap<&str, &str> = HashMap::new(); // research id -> building id
    for b in &f.buildings {
        for r in &b.research {
            if research_in.insert(r.id.as_str(), b.id.as_str()).is_some() {
                rep.add(Kind::Duplicate, format!("{name}: two researches share the id \"{}\"", r.id));
            }
        }
    }

    // ---- Wires ----
    let mut wire = |from: String, what: &str, id: &str, exists: bool| {
        if !exists {
            rep.add(Kind::BrokenWire, format!("{name}: {from} {what} \"{id}\", which doesn't exist"));
        }
    };
    for b in &f.buildings {
        for u in &b.trains {
            wire(format!("building {}", b.id), "trains", u, unit_ids.contains(u.as_str()));
        }
        for r in &b.requires {
            wire(format!("building {}", b.id), "requires", r, building_ids.contains(r.as_str()));
        }
        for u in &b.upgrades {
            wire(format!("building {}", b.id), "upgrades into", u, building_ids.contains(u.as_str()));
        }
        for res in &b.research {
            for r in &res.requires {
                wire(format!("research {}", res.id), "requires", r, building_ids.contains(r.as_str()));
            }
            for e in &res.effects {
                for u in &e.units {
                    wire(format!("research {}", res.id), "improves", u, unit_ids.contains(u.as_str()));
                }
            }
        }
    }
    for u in &f.units {
        for r in &u.requires {
            wire(format!("unit {}", u.id), "requires", r, building_ids.contains(r.as_str()));
        }
        for a in &u.abilities {
            let from = format!("unit {}'s ability {}", u.id, a.name());
            if let Some(r) = a.research() {
                wire(from.clone(), "is unlocked by research", r, research_in.contains_key(r));
            }
            match a {
                Ability::Build { buildings, .. } => {
                    for b in buildings {
                        wire(from.clone(), "builds", b, building_ids.contains(b.as_str()));
                    }
                }
                Ability::Transform { into, .. } => {
                    for t in into {
                        wire(from.clone(), "turns into", t, unit_ids.contains(t.as_str()));
                    }
                }
                Ability::Deathtouch { summons: Some(s), .. } => {
                    wire(from.clone(), "summons", &s.unit, unit_ids.contains(s.unit.as_str()));
                }
                _ => {}
            }
        }
    }

    // ---- Upgrades: one building each comes from, the same size and place,
    // and no going round in a circle ----
    let mut upgraded_from: HashMap<&str, &str> = HashMap::new();
    for b in &f.buildings {
        for u in &b.upgrades {
            if *u == b.id {
                rep.add(Kind::Rule, format!("{name}: building {} upgrades into itself", b.id));
            } else if let Some(other) = upgraded_from.insert(u.as_str(), b.id.as_str()) {
                rep.add(Kind::Rule, format!("{name}: building {u} is upgraded from both {other} and {}; it can come from one building only", b.id));
            }
            if let Some(t) = f.buildings.iter().find(|t| t.id == *u)
                && (t.size != b.size || t.placement != b.placement || t.on_node != b.on_node)
            {
                rep.add(Kind::Rule, format!("{name}: {} upgrades into {u}, which needs the same size and placement", b.id));
            }
        }
    }
    for b in &f.buildings {
        let mut at = b.id.as_str();
        let mut steps = 0;
        while let Some(&p) = upgraded_from.get(at) {
            steps += 1;
            if p == b.id || steps > f.buildings.len() {
                rep.add(Kind::Rule, format!("{name}: the upgrades from {} go round in a circle", b.id));
                break;
            }
            at = p;
        }
    }

    // ---- How each unit is made ----
    let mut trained_by: HashMap<&str, Vec<&str>> = HashMap::new();
    for b in &f.buildings {
        for u in &b.trains {
            trained_by.entry(u.as_str()).or_default().push(b.id.as_str());
        }
    }
    let mut made_from: HashMap<&str, Vec<(&str, Option<&str>)>> = HashMap::new(); // unit -> (source unit, research)
    for u in &f.units {
        for a in &u.abilities {
            let targets: Vec<&str> = match a {
                Ability::Transform { into, .. } => into.iter().map(|s| s.as_str()).collect(),
                Ability::Deathtouch { summons: Some(s), .. } => vec![s.unit.as_str()],
                _ => vec![],
            };
            for t in targets {
                made_from.entry(t).or_default().push((u.id.as_str(), a.research()));
            }
        }
    }
    for u in &f.units {
        // (What a campaign level hands over needs nothing to make it: a hero of
        // hero survival. Its socket says so by holding its price.)
        let handed_over = u.socket.as_ref().is_some_and(|s| s.fixed_price);
        if u.start_count == 0 && !handed_over && !trained_by.contains_key(u.id.as_str()) && !made_from.contains_key(u.id.as_str()) {
            rep.add(
                Kind::NotMadeAnywhere,
                format!("{name}: no building trains {}, nothing turns into it or summons it, and none start the match", u.id),
            );
        }
    }

    // ---- What can ever be had, starting from the first units and buildings ----
    let mut have_b: HashSet<&str> = f.buildings.iter().filter(|b| b.start_count > 0).map(|b| b.id.as_str()).collect();
    let mut have_u: HashSet<&str> = f.units.iter().filter(|u| u.start_count > 0).map(|u| u.id.as_str()).collect();
    let mut have_r: HashSet<&str> = HashSet::new();
    let researched = |r: Option<&str>, have_r: &HashSet<&str>| r.is_none_or(|r| have_r.contains(r));
    loop {
        let mut changed = false;
        for b in &f.buildings {
            if have_b.contains(b.id.as_str()) {
                continue;
            }
            let reqs = b.requires.iter().all(|r| have_b.contains(r.as_str()));
            let builder = f.units.iter().any(|u| {
                have_u.contains(u.id.as_str())
                    && u.abilities.iter().any(|a| {
                        matches!(a, Ability::Build { buildings, .. } if buildings.contains(&b.id))
                            && researched(a.research(), &have_r)
                    })
            });
            // (Or upgraded into, from a building that can be had.)
            let upgraded = upgraded_from.get(b.id.as_str()).is_some_and(|p| have_b.contains(p));
            if reqs && (builder || upgraded) {
                have_b.insert(&b.id);
                changed = true;
            }
        }
        for u in &f.units {
            if have_u.contains(u.id.as_str()) || !u.requires.iter().all(|r| have_b.contains(r.as_str())) {
                continue;
            }
            let trained = trained_by.get(u.id.as_str()).is_some_and(|bs| bs.iter().any(|b| have_b.contains(b)));
            let from = made_from
                .get(u.id.as_str())
                .is_some_and(|src| src.iter().any(|(s, r)| have_u.contains(s) && researched(*r, &have_r)));
            if trained || from {
                have_u.insert(&u.id);
                changed = true;
            }
        }
        for b in &f.buildings {
            for r in &b.research {
                if !have_r.contains(r.id.as_str())
                    && have_b.contains(b.id.as_str())
                    && r.requires.iter().all(|q| have_b.contains(q.as_str()))
                {
                    have_r.insert(&r.id);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for b in &f.buildings {
        if !have_b.contains(b.id.as_str()) {
            rep.add(Kind::NeverAvailable, format!("{name}: building {} can never be built: its prerequisites or builders are never available", b.id));
        }
        for r in &b.research {
            if !have_r.contains(r.id.as_str()) && have_b.contains(b.id.as_str()) {
                rep.add(Kind::NeverAvailable, format!("{name}: research {} can never be started: its prerequisites are never available", r.id));
            }
        }
    }
    for u in &f.units {
        if !have_u.contains(u.id.as_str()) && (trained_by.contains_key(u.id.as_str()) || made_from.contains_key(u.id.as_str())) {
            rep.add(Kind::NeverAvailable, format!("{name}: unit {} can never be made: its prerequisites are never available", u.id));
        }
    }

    // ---- Numbers ----
    for u in &f.units {
        let w = |s: &str| format!("{name}: {}'s {s}", u.id);
        rep.positive(&w("health"), u.health);
        rep.non_negative(&w("health regen"), u.health_regen);
        for (k, v) in [("melee", u.defenses.melee), ("ranged", u.defenses.ranged), ("special", u.defenses.special)] {
            if v.is_nan() || !(0.0..=crate::data::MOST_DEFENSE).contains(&v) {
                rep.add(Kind::OutOfRange, format!("{}: it must be at least 0% and at most {}%", w(&format!("{k} defense is {v}%")), crate::data::MOST_DEFENSE));
            }
        }
        rep.non_negative(&w("speed"), u.speed);
        rep.positive(&w("sight"), u.sight);
        let flies = u.movement.contains(&crate::data::Movement::Fly);
        if crate::art::find(&u.sprite, flies).is_none() {
            let fits: Vec<&str> = crate::art::forms().iter().filter(|f| f.air == flies).map(|f| f.name.as_str()).collect();
            let what = if flies { "a flier" } else { "a unit on the ground" };
            rep.add(Kind::Rule, format!("{}: {what} can be drawn as {}", w(&format!("sprite is \"{}\"", u.sprite)), fits.join(", ")));
        }
        rep.non_negative(&w("supply"), u.supply);
        rep.non_negative(&w("supply provided"), u.supply_provided);
        rep.non_negative(&w("build time"), u.build_time);
        if trained_by.contains_key(u.id.as_str()) && u.build_time <= 0.0 {
            rep.add(Kind::OutOfRange, format!("{}: a trained unit needs a build time", w("build time is 0")));
        }
        if let Some(l) = u.lifetime {
            rep.positive(&w("lifetime"), l);
        }
        if let Some(m) = u.mana {
            rep.non_negative(&w("starting mana"), m.start);
            rep.positive(&w("max mana"), m.max);
            rep.non_negative(&w("mana regen"), m.regen);
            if m.start > m.max {
                rep.add(Kind::OutOfRange, w(&format!("starting mana {} is more than its max {}", m.start, m.max)));
            }
        }
        // Movement rules (Henry): flying unchecks the rest, and climbing needs walking.
        let mv = &u.movement;
        if mv.contains(&Movement::Fly) && mv.len() > 1 {
            rep.add(Kind::Rule, w("movement has flying with other kinds; flying unchecks the others"));
        }
        if mv.contains(&Movement::Climb) && !mv.contains(&Movement::Walk) {
            rep.add(Kind::Rule, w("movement has climb without walk; climb is a sub-box of walk"));
        }
        if mv.is_empty() != (u.speed == 0.0) {
            rep.add(Kind::Rule, w("speed and movement disagree: a unit that can't move needs speed 0 and no movement, and the other way round"));
        } else if mv.is_empty() && !f.may_stand_still(&u.id) {
            rep.add(Kind::Rule, w("movement is empty: it walks or flies; only a form a unit changes into and back from can stand still"));
        } else if !mv.is_empty() && !mv.contains(&Movement::Walk) && !mv.contains(&Movement::Fly) {
            rep.add(Kind::Rule, w("movement has neither walk nor fly: one of them is always checked"));
        }
        if !mv.is_empty() && u.speed < crate::data::MIN_SPEED {
            rep.add(Kind::OutOfRange, format!("{}: a unit that moves goes at least {} tiles/s", w(&format!("speed is {}", u.speed)), crate::data::MIN_SPEED));
        }
        let flies = u.movement.contains(&Movement::Fly);
        for (i, a) in u.attacks.iter().enumerate() {
            check_attack(&mut rep, &w(&format!("attack {}", i + 1)), a, flies);
        }
        let max_mana = u.mana.map(|m| m.max).unwrap_or(0.0);
        for a in &u.abilities {
            check_ability(&mut rep, &w(&format!("ability {}", a.name())), a, u, max_mana);
        }
        // Henry's cost rule.
        if let Some(want) = expected_energy(u, rules)
            && want != u.cost.energy
        {
            rep.add(
                Kind::CostRule,
                format!(
                    "{name}: {} costs {} matter and {} energy, but the cost rule says {} matter and {} energy",
                    u.id,
                    u.cost.matter,
                    u.cost.energy,
                    u.cost.total() - want,
                    want
                ),
            );
        }
    }
    for b in &f.buildings {
        let w = |s: &str| format!("{name}: {}'s {s}", b.id);
        rep.positive(&w("HP"), b.hp);
        rep.non_negative(&w("health regen"), b.health_regen);
        if b.size[0] == 0 || b.size[1] == 0 {
            rep.add(Kind::OutOfRange, w("size has a zero side"));
        }
        rep.positive(&w("sight"), b.sight);
        rep.non_negative(&w("supply provided"), b.supply_provided);
        rep.positive(&w("collection speed"), b.collection_speed);
        if b.production_slots == 0 {
            rep.add(Kind::OutOfRange, w("production slots are 0"));
        }
        for (i, a) in b.attacks.iter().enumerate() {
            check_attack(&mut rep, &w(&format!("attack {}", i + 1)), a, false);
        }
        for r in &b.research {
            let rw = format!("{name}: research {}'s", r.id);
            rep.positive(&format!("{rw} time"), r.time);
            if r.levels == 0 {
                rep.add(Kind::OutOfRange, format!("{rw} levels are 0"));
            }
            for e in &r.effects {
                if e.add == 0.0 || e.add.is_nan() {
                    rep.add(Kind::OutOfRange, format!("{rw} effect on {:?} adds nothing", e.stat));
                }
            }
        }
    }
    rep.0
}

fn check_attack(rep: &mut Report, what: &str, a: &Attack, flies: bool) {
    rep.positive(&format!("{what}'s damage"), a.damage);
    rep.positive(&format!("{what}'s cooldown"), a.cooldown);
    rep.positive(&format!("{what}'s range"), a.range);
    if a.range > crate::data::MOST_RANGE {
        rep.add(Kind::OutOfRange, format!("{what}'s range is {}; no attack reaches further than {}", a.range, crate::data::MOST_RANGE));
    }
    rep.non_negative(&format!("{what}'s minimum range"), a.min_range);
    if a.min_range >= a.range {
        rep.add(Kind::OutOfRange, format!("{what}'s minimum range {} isn't less than its range {}", a.min_range, a.range));
    }
    if let Some(area) = a.area {
        rep.positive(&format!("{what}'s area radius"), area.radius);
        if let Some(full) = area.full_radius {
            if !matches!(area.shape, crate::data::AreaShape::Splash | crate::data::AreaShape::Cone) {
                rep.add(Kind::OutOfRange, format!("{what} has a full-damage radius, but only splash and cones fall off"));
            }
            if full.is_nan() || full < 0.0 || full > area.radius {
                rep.add(Kind::OutOfRange, format!("{what}'s full-damage radius is {full}; it must be from 0 to the area's radius"));
            }
        }
        if a.kind != AttackType::Special {
            rep.add(Kind::Rule, format!("{what} hits an area but isn't special; area attacks are special"));
        }
    }
    // Henry, 2026-12-09: melee reaches as far as all melee does.
    if a.kind == AttackType::Melee && (a.range - crate::data::MELEE_RANGE).abs() > 1e-9 {
        rep.add(Kind::Rule, format!("{what} is melee with range {}; melee reaches {}", a.range, crate::data::MELEE_RANGE));
    }
        // Henry: a ground unit's melee can't hit fliers, and a flier's melee hits only fliers.
    if a.kind == AttackType::Melee && !flies && a.targets != Targets::Ground {
        rep.add(Kind::Rule, format!("{what} is a ground unit's melee but can hit air; ground melee can't hit fliers"));
    }
    if a.kind == AttackType::Melee && flies && a.targets != Targets::Air {
        rep.add(Kind::Rule, format!("{what} is a flier's melee but can hit ground; a flier's melee hits only fliers"));
    }
    check_effects(rep, what, &a.effects);
}

fn check_effects(rep: &mut Report, what: &str, effects: &[Effect]) {
    for e in effects {
        match e {
            Effect::Poison { damage, duration } => {
                rep.positive(&format!("{what}'s poison damage"), *damage);
                rep.positive(&format!("{what}'s poison duration"), *duration);
            }
            Effect::Slow { move_percent, attack_percent, duration } => {
                rep.percent(&format!("{what}'s slow to movement"), *move_percent);
                rep.percent(&format!("{what}'s slow to attacks"), *attack_percent);
                if *move_percent == 0.0 && *attack_percent == 0.0 {
                    rep.add(Kind::OutOfRange, format!("{what}'s slow slows nothing"));
                }
                rep.positive(&format!("{what}'s slow duration"), *duration);
            }
            Effect::Weaken { defense_percent, attack_percent, duration, max_stacks } => {
                rep.percent(&format!("{what}'s weakening of defenses"), *defense_percent);
                rep.percent(&format!("{what}'s slowing of attacks"), *attack_percent);
                rep.positive(&format!("{what}'s weakening duration"), *duration);
                if *max_stacks == 0 {
                    rep.add(Kind::OutOfRange, format!("{what}'s weakening stacks up to 0 times"));
                }
            }
            Effect::Lifelink { percent } => {
                if percent.is_nan() || !(*percent > 0.0 && *percent <= 100.0) {
                    rep.add(Kind::OutOfRange, format!("{what}'s lifelink heals {percent}% of its damage; it must be above 0 and at most 100"));
                }
            }
        }
    }
}

fn check_ability(rep: &mut Report, what: &str, a: &Ability, unit: &Unit, max_mana: f64) {
    if let Some(c) = a.cooldown()
        && (c.is_nan() || c < 0.0)
    {
        rep.add(Kind::OutOfRange, format!("{what}'s cooldown is {c}; it must be 0 or more"));
    }
    let cost = a.mana_cost();
    rep.non_negative(&format!("{what}'s mana cost"), cost);
    if cost > max_mana {
        rep.add(
            Kind::OutOfRange,
            format!("{what} costs {cost} mana, more than the {max_mana} the unit can hold, so it can never be used"),
        );
    }
    let pos = |rep: &mut Report, field: &str, v: f64| rep.positive(&format!("{what}'s {field}"), v);
    match a {
        Ability::Build { buildings, .. } => {
            if buildings.is_empty() {
                rep.add(Kind::OutOfRange, format!("{what} builds nothing"));
            }
        }
        Ability::Gather { sharing, max_per_node, deposit, amount, time, rate, .. } => {
            match deposit {
                Deposit::CarryBack => match (amount, time) {
                    (Some(am), Some(t)) => {
                        pos(rep, "amount per trip", *am);
                        pos(rep, "time per trip", *t);
                    }
                    _ => rep.add(Kind::OutOfRange, format!("{what} carries it back but has no amount or time per trip")),
                },
                Deposit::Instant => match rate {
                    Some(r) => pos(rep, "rate", *r),
                    None => rep.add(Kind::OutOfRange, format!("{what} deposits instantly but has no rate")),
                },
            }
            match (sharing, max_per_node) {
                (Sharing::OnePerNode, Some(n)) if *n != 1 => {
                    rep.add(Kind::OutOfRange, format!("{what} is one-per-node but allows {n} per node"))
                }
                (Sharing::MultiplesOk, Some(0)) => rep.add(Kind::OutOfRange, format!("{what} allows 0 per node")),
                _ => {}
            }
        }
        Ability::Invisibility { mana_cost, duration, .. } => {
            rep.non_negative(&format!("{what}'s mana cost"), *mana_cost);
            if let Some(d) = duration {
                pos(rep, "duration", *d);
            }
            if *mana_cost > max_mana {
                rep.add(Kind::OutOfRange, format!("{what} costs {mana_cost} mana, more than the unit can hold"));
            }
        }
        Ability::Stim { health_cost, attack_speed_percent, move_speed_percent, duration, .. } => {
            rep.non_negative(&format!("{what}'s health cost"), *health_cost);
            if *health_cost >= unit.health {
                rep.add(Kind::OutOfRange, format!("{what} costs {health_cost} health, all the unit has or more"));
            }
            for (field, v) in [("attack speed bonus", *attack_speed_percent), ("move speed bonus", *move_speed_percent)] {
                if v.is_nan() || !(0.0..=300.0).contains(&v) {
                    rep.add(Kind::OutOfRange, format!("{what}'s {field} is {v}%; it must be from 0 to 300"));
                }
            }
            pos(rep, "duration", *duration);
        }
        Ability::Heal { health_per_mana, amount, range, .. } => {
            pos(rep, "health per mana", *health_per_mana);
            pos(rep, "health healed each time", *amount);
            pos(rep, "range", *range);
            if max_mana <= 0.0 {
                rep.add(Kind::OutOfRange, format!("{what} heals with mana, but the unit has none"));
            }
        }
        Ability::Lockdown { range, duration, .. } => {
            pos(rep, "range", *range);
            pos(rep, "duration", *duration);
        }
        Ability::DefensiveMatrix { range, absorbs, duration, .. } => {
            pos(rep, "range", *range);
            pos(rep, "absorbed damage", *absorbs);
            pos(rep, "duration", *duration);
        }
        Ability::Emp { range, radius, .. } => {
            pos(rep, "range", *range);
            pos(rep, "radius", *radius);
        }
        Ability::PoisonCloud { range, radius, damage, duration, .. } => {
            pos(rep, "range", *range);
            pos(rep, "radius", *radius);
            pos(rep, "damage", *damage);
            pos(rep, "duration", *duration);
        }
        Ability::SlowCloud { range, radius, move_percent, attack_percent, duration, .. } => {
            pos(rep, "range", *range);
            pos(rep, "radius", *radius);
            rep.percent(&format!("{what}'s slow to movement"), *move_percent);
            rep.percent(&format!("{what}'s slow to attacks"), *attack_percent);
            pos(rep, "duration", *duration);
        }
        Ability::SpellAttack { range, damage, .. } => {
            pos(rep, "range", *range);
            pos(rep, "damage", *damage);
        }
        Ability::Deathtouch { range, percent, summons, .. } => {
            pos(rep, "range", *range);
            if percent.is_nan() || !(*percent > 0.0 && *percent <= 100.0) {
                rep.add(Kind::OutOfRange, format!("{what} takes {percent}% of maximum health; it must be above 0 and at most 100"));
            }
            if let Some(s) = summons
                && s.count == 0
            {
                rep.add(Kind::OutOfRange, format!("{what} summons 0 units"));
            }
        }
        Ability::EnhancedAttack { health_cost, damage_percent, effects, .. } => {
            rep.non_negative(&format!("{what}'s health cost"), *health_cost);
            if *health_cost >= unit.health {
                rep.add(Kind::OutOfRange, format!("{what} costs {health_cost} health, all the unit has or more"));
            }
            if damage_percent.is_nan() || !(0.0..=MOST_RAISE).contains(damage_percent) {
                rep.add(Kind::OutOfRange, format!("{what} does {damage_percent}% more damage; it must be from 0 to {MOST_RAISE}"));
            }
            if *damage_percent == 0.0 && effects.is_empty() {
                rep.add(Kind::OutOfRange, format!("{what} adds nothing to an attack"));
            }
            check_effects(rep, what, effects);
        }
        Ability::Blink { range, .. } => pos(rep, "range", *range),
        Ability::ManaBurn { range, amount, damage_per_mana, .. } => {
            pos(rep, "range", *range);
            pos(rep, "mana burnt", *amount);
            rep.non_negative(&format!("{what}'s damage per mana"), *damage_per_mana);
        }
        Ability::Buff { on, raises, mana_cost, range, radius, duration, cooldown, .. } => {
            if raises.each().iter().all(|(_, v)| *v == 0.0) {
                rep.add(Kind::OutOfRange, format!("{what} raises nothing"));
            }
            for (key, v) in raises.each() {
                let most = match key {
                    "attack_range" => crate::data::MOST_RANGE,
                    "melee_defense" | "ranged_defense" | "special_defense" => crate::data::MOST_DEFENSE,
                    "health_regen" => 1000.0,
                    _ => MOST_RAISE,
                };
                if v.is_nan() || !(0.0..=most).contains(&v) {
                    rep.add(Kind::OutOfRange, format!("{what}'s {} is {v}; it must be from 0 to {most}", key.replace('_', " ")));
                }
            }
            rep.non_negative(&format!("{what}'s range"), *range);
            if *on == BuffOn::Ally {
                pos(rep, "range", *range);
            }
            if matches!(on, BuffOn::Area | BuffOn::Aura) {
                pos(rep, "radius", *radius);
            }
            if *on == BuffOn::Aura {
                if *mana_cost != 0.0 || *duration != 0.0 || *cooldown != 0.0 {
                    rep.add(Kind::OutOfRange, format!("{what} is an aura, which is always on: it has no mana cost, duration or cooldown"));
                }
            } else {
                pos(rep, "duration", *duration);
            }
        }
        Ability::Transform { into, .. } => {
            if into.is_empty() {
                rep.add(Kind::OutOfRange, format!("{what} turns into nothing"));
            }
        }
        Ability::Detection { .. } => {}
    }
}

/// Checks the shared rules.
pub fn check_rules(r: &Rules) -> Vec<Problem> {
    let mut rep = Report(Vec::new());
    if r.ticks_per_second == 0 || r.tile_px == 0 {
        rep.add(Kind::OutOfRange, "rules: ticks per second and tile size must be more than 0".into());
    }
    rep.positive("rules: max supply", r.max_supply);
    rep.positive("rules: building seconds per HP", r.building_seconds_per_hp);
    for (k, v) in [("melee", r.building_defenses.melee), ("ranged", r.building_defenses.ranged), ("special", r.building_defenses.special)] {
        if v.is_nan() || !(0.0..=crate::data::MOST_DEFENSE).contains(&v) {
            rep.add(Kind::OutOfRange, format!("rules: building {k} defense is {v}%; it must be at least 0% and at most {}%", crate::data::MOST_DEFENSE));
        }
    }
    let c = &r.cost_rule;
    if c.max_percent > 100 || c.percent_per_ability == 0 || c.round_to == 0 {
        rep.add(Kind::OutOfRange, "rules: the cost rule needs a share above 0, a maximum of at most 100, and rounding above 0".into());
    }
    rep.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::RULES_TOML;
    use crate::test_factions::{TERRAN_TOML, ZERG_TOML};

    fn rules() -> Rules {
        Rules::parse(RULES_TOML).unwrap()
    }

    fn problems(toml: &str) -> Vec<Problem> {
        check_faction(&Faction::parse(toml).expect("parses"), &rules())
    }

    /// Replaces the first `old` after the line `id = "<id>"`.
    fn plant(toml: &str, id: &str, old: &str, new: &str) -> String {
        let anchor = format!("id = \"{id}\"");
        let start = toml.find(&anchor).unwrap_or_else(|| panic!("no {anchor}"));
        let at = start + toml[start..].find(old).unwrap_or_else(|| panic!("no {old} after {anchor}"));
        format!("{}{}{}", &toml[..at], new, &toml[at + old.len()..])
    }

    fn has(ps: &[Problem], kind: Kind) -> bool {
        ps.iter().any(|p| p.kind == kind)
    }

    /// Henry, 2026-12-18: "there should be a (very low) minimum speed and walk or fly should
    /// always be selected, one or the other". Only a form a unit changes into and back from
    /// stands still: the Siege Tank in Siege Mode, not the Siege Tank or a Marine.
    #[test]
    fn a_unit_walks_or_flies_at_the_least_speed_unless_its_a_form_that_stands_still() {
        let t = Faction::parse(TERRAN_TOML).unwrap();
        assert!(t.may_stand_still("siege_tank_sieged"));
        assert!(!t.may_stand_still("siege_tank") && !t.may_stand_still("marine"));
        let still = plant(&plant(TERRAN_TOML, "marine", "speed = 2.98", "speed = 0"), "marine", "movement = [\"walk\"]", "movement = []");
        assert!(problems(&still).iter().any(|p| p.kind == Kind::Rule && p.message.contains("walks or flies")), "{:?}", problems(&still));
        let slow = plant(TERRAN_TOML, "marine", "speed = 2.98", "speed = 0.1");
        assert!(problems(&slow).iter().any(|p| p.kind == Kind::OutOfRange && p.message.contains("at least 0.25")), "{:?}", problems(&slow));
        let ok = plant(TERRAN_TOML, "marine", "speed = 2.98", "speed = 0.25");
        assert!(problems(&ok).is_empty(), "{:?}", problems(&ok));
    }

    #[test]
    fn both_factions_and_the_rules_pass() {
        assert_eq!(check_rules(&rules()), vec![]);
        for toml in [TERRAN_TOML, ZERG_TOML] {
            let ps = problems(toml);
            assert!(ps.is_empty(), "{}", ps.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("\n"));
        }
        let t = Faction::parse(TERRAN_TOML).unwrap();
        let z = Faction::parse(ZERG_TOML).unwrap();
        assert_eq!((t.units.len(), t.buildings.len()), (13, 15));
        assert_eq!((z.units.len(), z.buildings.len()), (13, 14));
    }

    /// Upgrades: a building comes from one other at most, has its size and
    /// placement, and they don't go round in a circle.
    #[test]
    fn catches_upgrades_that_cant_work() {
        let with = |f: &dyn Fn(&mut Faction)| {
            let mut t = Faction::parse(TERRAN_TOML).unwrap();
            f(&mut t);
            check_faction(&t, &rules()).into_iter().filter(|p| p.kind == Kind::Rule || p.kind == Kind::BrokenWire).map(|p| p.to_string()).collect::<Vec<_>>()
        };
        let b = |t: &mut Faction, id: &str| t.buildings.iter().position(|b| b.id == id).unwrap();
        // A Barracks that can become a Factory is fine (they're the same size).
        assert_eq!(with(&|t| { let i = b(t, "barracks"); t.buildings[i].upgrades = vec!["factory".into()]; }), Vec::<String>::new());
        assert!(with(&|t| { let i = b(t, "barracks"); t.buildings[i].upgrades = vec!["barracks".into()]; })[0].contains("into itself"));
        assert!(with(&|t| { let i = b(t, "barracks"); t.buildings[i].upgrades = vec!["supply_depot".into()]; })[0].contains("same size"));
        assert!(with(&|t| { let i = b(t, "barracks"); t.buildings[i].upgrades = vec!["castle".into()]; })[0].contains("doesn't exist"));
        assert!(with(&|t| {
            let (i, j) = (b(t, "barracks"), b(t, "factory"));
            t.buildings[i].upgrades = vec!["factory".into()];
            t.buildings[j].upgrades = vec!["barracks".into()];
        })
        .iter()
        .any(|p| p.contains("circle")));
        assert!(with(&|t| {
            let (i, j) = (b(t, "barracks"), b(t, "starport"));
            t.buildings[i].upgrades = vec!["factory".into()];
            t.buildings[j].upgrades = vec!["factory".into()];
        })
        .iter()
        .any(|p| p.contains("one building only")));
    }

    #[test]
    fn catches_a_broken_wire() {
        let bad = plant(TERRAN_TOML, "barracks", "\"ghost\"]", "\"ghost\", \"spectre\"]");
        let ps = problems(&bad);
        assert!(has(&ps, Kind::BrokenWire), "{ps:?}");
    }

    #[test]
    fn catches_a_prerequisite_that_can_never_be_met() {
        // The Academy now requires itself.
        let bad = plant(TERRAN_TOML, "academy", "requires = [\"barracks\"]", "requires = [\"academy\"]");
        let ps = problems(&bad);
        assert!(has(&ps, Kind::NeverAvailable), "{ps:?}");
        assert!(ps.iter().any(|p| p.message.contains("firebat")), "units needing the Academy are flagged too: {ps:?}");
    }

    #[test]
    fn catches_a_unit_no_building_makes() {
        let bad = plant(ZERG_TOML, "hatchery", "\"defiler\", ", "");
        let ps = problems(&bad);
        assert!(has(&ps, Kind::NotMadeAnywhere), "{ps:?}");
    }

    #[test]
    fn catches_an_ability_with_numbers_out_of_range() {
        // Lockdown costing more mana than a Ghost can hold.
        let bad = plant(TERRAN_TOML, "ghost", "mana_cost = 100", "mana_cost = 300");
        let ps = problems(&bad);
        assert!(has(&ps, Kind::OutOfRange), "{ps:?}");
    }

    #[test]
    fn catches_a_cost_that_breaks_the_cost_rule() {
        let bad = plant(TERRAN_TOML, "wraith", "cost = { matter = 185, energy = 65 }", "cost = { matter = 250, energy = 0 }");
        let ps = problems(&bad);
        assert!(has(&ps, Kind::CostRule), "{ps:?}");
    }

    #[test]
    fn catches_broken_game_rules() {
        let bad = plant(ZERG_TOML, "zergling", "targets = \"ground\"", "targets = \"both\"");
        assert!(has(&problems(&bad), Kind::Rule));
        let bad = plant(ZERG_TOML, "mutalisk", "movement = [\"fly\"]", "movement = [\"fly\", \"walk\"]");
        assert!(has(&problems(&bad), Kind::Rule));
        // A flier's melee that hits ground.
        let bad = plant(ZERG_TOML, "broodling", "movement = [\"walk\"]", "movement = [\"fly\"]");
        assert!(problems(&bad).iter().any(|p| p.kind == Kind::Rule && p.message.contains("flier's melee")));
        // Melee that reaches further than melee does (Henry, 2026-12-09).
        let zergling = ZERG_TOML.find("id = \"zergling\"").unwrap();
        let at = zergling + ZERG_TOML[zergling..].find("range = 0.5").unwrap();
        let bad = format!("{}range = 2{}", &ZERG_TOML[..at], &ZERG_TOML[at + "range = 0.5".len()..]);
        assert!(problems(&bad).iter().any(|p| p.kind == Kind::Rule && p.message.contains("melee reaches 0.5")), "{:?}", problems(&bad));
    }

    #[test]
    fn typos_in_field_names_are_refused() {
        let bad = plant(TERRAN_TOML, "marine", "health = 40", "helth = 40");
        assert!(Faction::parse(&bad).is_err());
        let bad = plant(TERRAN_TOML, "ghost", "mana_cost = 100", "mana_cots = 100");
        assert!(Faction::parse(&bad).is_err(), "unknown fields inside abilities are refused too");
    }

    #[test]
    fn cost_rule_rounds_halves_up() {
        let t = Faction::parse(TERRAN_TOML).unwrap();
        // The Siege Tank's one ability is 25% of 250 = 62.5, which rounds up to 65.
        assert_eq!(expected_energy(t.unit("siege_tank").unwrap(), &rules()), Some(65));
        // The SCV's worker abilities don't count.
        assert_eq!(expected_energy(t.unit("scv").unwrap(), &rules()), Some(0));
    }
}
