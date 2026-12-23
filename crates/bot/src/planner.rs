//! Works a build order out from a faction's data, so the bot can play a faction
//! nobody has written a build order for. Nothing here names a unit or a building:
//! it reads what each one costs, needs, trains, researches and can do.
//!
//! How it reasons:
//! - **The basics** come straight from the data: the worker is the unit that
//!   gathers, the main building is what trains it, supply comes from whatever
//!   provides it, and energy from the building that stands on energy nodes.
//! - **Each fighting unit gets a score**: strength for its cost, times strength for
//!   its supply, marked down for how much has to be built before it can be made.
//!   Melee units count for less, since only some of a crowd can reach.
//! - **The army** is the best-scoring units (up to four, each at least 40% as good
//!   as the best), always including the one that takes the least to unlock, so
//!   there's something to defend with early. Their shares follow their scores. A
//!   healer is added if there is one, and something that can shoot up if nothing
//!   else can.
//! - **The buildings** to unlock those units go up cheapest first, on a fixed
//!   timetable of worker counts, with energy, expansions, more production and the
//!   buildings for useful research fitted in between.
//! - **Research** is whatever improves the army's units, best value first.
//! - **Once the enemy's army has been seen,** the army is chosen again to suit it
//!   (`Composer`): the bot tries each of its units against each kind of enemy unit
//!   it has seen, in a small practice fight for the same money on open ground, and
//!   makes the ones that do best. It builds whatever those need.

use std::collections::{BTreeMap, BTreeSet};

use autorts_sim::combat::AbilityRules;
use autorts_sim::data::{Resource, Targets};
use autorts_sim::game::Game;
use autorts_sim::terrain::TILE;

use crate::build::{At, Count, Plan, Site, Step};
use crate::duel::{Duel, Switches};
use crate::fight::{Answer, Prediction, Trial, ask_for};
use crate::intel::kind_power;
use crate::mixes::{Mixes, Now, Terms};

/// What kind of plan to make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Bot v0's: a mixed army, expansions, research.
    Full,
    /// Reference bot 0's: workers, the buildings for one unit, and that unit.
    Simple,
    /// The rush's: a handful of workers, the buildings for the opening unit as
    /// soon as they can be paid for, and nothing but that unit after.
    Rush,
}

/// One unit the plan might make.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub kind: usize,
    /// The building that trains it.
    pub producer: usize,
    /// Everything that has to exist before it can be trained, beyond what the
    /// side starts with: requirements first.
    pub tech: Vec<usize>,
    tech_cost: u32,
    score: f64,
    hits_air: bool,
    uses_energy: bool,
    /// Whether it has an attack, in some form of it.
    fights: bool,
}

struct Facts<'a> {
    g: &'a Game,
    faction: usize,
    /// Building kinds a side starts with.
    owned: BTreeSet<usize>,
    /// Whether a unit that only fights in another form (one that has to dig
    /// in or set up to strike) is one to make, and one that another unit turns
    /// into for a price (`made_from`). (From bot v4. The earlier bots never
    /// made either.)
    forms: bool,
    /// Whether a unit with no attack, not even in another form, is one to make if it can do
    /// something for the others or to the enemy. (For choosing by mixes, `mixes`, where its worth
    /// shows; by itself it's worth nothing.)
    helpers: bool,
}

fn total(c: autorts_sim::data::Cost) -> u32 {
    c.matter + c.energy
}

impl Facts<'_> {
    fn buildings(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.g.building_kinds.len()).filter(|&k| self.g.building_kinds[k].faction == self.faction)
    }

    fn units(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.g.units.len()).filter(|&k| self.g.units[k].faction == self.faction)
    }

    /// The buildings needed for `wants` that aren't in `have`, requirements first.
    fn needs(&self, wants: &[usize], have: &BTreeSet<usize>) -> Vec<usize> {
        fn visit(g: &Game, b: usize, have: &BTreeSet<usize>, out: &mut Vec<usize>, depth: u32) {
            if have.contains(&b) || out.contains(&b) || depth > 32 {
                return;
            }
            for &r in &g.building_kinds[b].requires {
                visit(g, r, have, out, depth + 1);
            }
            // A building that comes by upgrading needs the one it's upgraded from.
            if let Some(from) = g.building_kinds[b].upgraded_from {
                visit(g, from, have, out, depth + 1);
            }
            out.push(b);
        }
        let mut out = Vec::new();
        for &b in wants {
            visit(self.g, b, have, &mut out, 0);
        }
        out
    }

    fn cost_of(&self, buildings: &[usize]) -> u32 {
        buildings.iter().map(|&b| total(self.g.building_kinds[b].cost)).sum()
    }

    /// The building that trains a unit: one the side starts with if there is one,
    /// otherwise the cheapest to get.
    fn producer(&self, unit: usize) -> Option<usize> {
        self.buildings()
            .filter(|&b| self.g.building_kinds[b].trains.contains(&unit))
            .min_by_key(|&b| (!self.owned.contains(&b), self.cost_of(&self.needs(&[b], &self.owned)), b))
    }

    /// What has to be built before a unit can be trained.
    fn unit_tech(&self, unit: usize, producer: usize, have: &BTreeSet<usize>) -> Vec<usize> {
        let mut wants = vec![producer];
        wants.extend(self.g.units[unit].requires.iter().copied());
        self.needs(&wants, have)
    }

    /// The kind a unit fights as: itself, or, with no attack of its own, the
    /// strongest form it can switch to and back from.
    fn arms(&self, kind: usize) -> Option<usize> {
        let g = self.g;
        if !g.combat_kinds[kind].attacks.is_empty() {
            return Some(kind);
        }
        if !self.forms {
            return None;
        }
        let power = |f: usize| crate::intel::attack_power(&g.combat_kinds[f].attacks, g.combat_kinds[f].health);
        crate::tactics::forms(g, kind).into_iter().filter(|&f| !g.combat_kinds[f].attacks.is_empty()).max_by_key(|&f| (power(f), std::cmp::Reverse(f)))
    }

    /// The unit this one has to be made as first, if nothing trains it.
    fn made_from(&self, kind: usize) -> Option<usize> {
        if self.forms { made_from(self.g, kind) } else { None }
    }

    fn candidate(&self, kind: usize) -> Option<Candidate> {
        let g = self.g;
        let u = &g.units[kind];
        if !u.gather.is_empty() {
            return None;
        }
        let helps = || self.helpers && g.combat_kinds[kind].abilities.iter().any(|a| !matches!(a.rules, AbilityRules::Transform { .. }));
        let ck = &g.combat_kinds[self.arms(kind).or_else(|| helps().then_some(kind))?];
        // (What another turns into needs what that one needs as well, and has cost both.)
        let first = self.made_from(kind);
        let producer = self.producer(first.unwrap_or(kind))?;
        let mut tech = self.unit_tech(first.unwrap_or(kind), producer, &self.owned);
        if first.is_some() {
            let have = self.owned.iter().chain(&tech).copied().collect();
            tech.extend(self.needs(&u.requires, &have));
        }
        let tech_cost = self.cost_of(&tech);
        let reach = ck.attacks.iter().map(|a| a.range).max().unwrap_or(0);
        // Melee: only the front of a crowd gets to fight.
        let power = kind_power(g, kind) as f64 * if reach < 3 * TILE as i64 / 2 { 0.7 } else { 1.0 };
        let cost = (total(u.cost) + first.map_or(0, |k| total(g.units[k].cost))).max(1) as f64;
        let supply = (u.supply2 as f64 / 2.0).max(0.5);
        let score = (power / cost) * (power / supply) / (1.0 + tech_cost as f64 / 1000.0);
        Some(Candidate {
            kind,
            producer,
            tech_cost,
            score,
            hits_air: ck.attacks.iter().any(|a| a.targets != Targets::Ground),
            fights: self.arms(kind).is_some(),
            uses_energy: u.cost.energy > 0 || first.is_some_and(|k| g.units[k].cost.energy > 0) || tech.iter().any(|&b| g.building_kinds[b].cost.energy > 0),
            tech,
        })
    }

    fn hits_ground(&self, kind: usize) -> bool {
        self.arms(kind).is_some_and(|f| self.g.combat_kinds[f].attacks.iter().any(|a| a.targets != Targets::Air))
    }
}

/// The plan for a faction, worked out from its data.
pub fn plan(g: &Game, faction: usize, style: Style) -> Plan {
    plan_with(g, faction, style, false)
}

fn plan_with(g: &Game, faction: usize, style: Style, forms: bool) -> Plan {
    let owned: BTreeSet<usize> = (0..g.building_kinds.len()).filter(|&k| g.building_kinds[k].faction == faction && g.building_kinds[k].start_count > 0).collect();
    // The worker gathers; the main building trains it.
    let gatherers: Vec<usize> = (0..g.units.len()).filter(|&k| g.units[k].faction == faction && !g.units[k].gather.is_empty()).collect();
    let Some(&worker) = gatherers.iter().max_by_key(|&&k| (g.units[k].start_count, std::cmp::Reverse(k))) else { return Plan::default() };
    let trains_worker = |b: usize| g.building_kinds[b].faction == faction && g.building_kinds[b].trains.contains(&worker);
    let Some(hall) = (0..g.building_kinds.len()).filter(|&b| trains_worker(b)).max_by_key(|&b| (owned.contains(&b), std::cmp::Reverse(b))) else { return Plan::default() };
    let f = Facts { g, faction, owned, forms, helpers: false };

    // Supply: the building (other than the main one) or unit that gives the most
    // for its cost.
    let supply_building = f
        .buildings()
        .filter(|&b| b != hall && g.building_kinds[b].supply_provided2 > 0 && g.building_kinds[b].trains.is_empty())
        .max_by_key(|&b| (g.building_kinds[b].supply_provided2 * 1000 / total(g.building_kinds[b].cost).max(1), b));
    let supply_unit = f
        .units()
        .filter(|&u| g.units[u].supply_provided2 > 0 && f.producer(u).is_some())
        .max_by_key(|&u| (g.units[u].supply_provided2 * 1000 / total(g.units[u].cost).max(1), u));
    let fast = g.building_kinds[hall].slots > 1;

    // The units worth making, best first. They have to be able to hit the ground.
    let all: Vec<Candidate> = f.units().filter_map(|k| f.candidate(k)).collect();
    let mut ground: Vec<Candidate> = all.iter().filter(|c| f.hits_ground(c.kind)).cloned().collect();
    // (A unit that only fights in another form isn't one to open with, or to
    // make before the enemy's army has been seen, unless there's nothing
    // else: whether it's worth making is for the practice fights to say.)
    let plain = |c: &Candidate| !g.combat_kinds[c.kind].attacks.is_empty();
    if ground.iter().any(plain) {
        ground.retain(plain);
    }
    ground.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.kind.cmp(&b.kind)));
    // The one that takes the least to unlock: the opening's unit.
    let Some(core) = ground.iter().min_by(|a, b| a.tech_cost.cmp(&b.tech_cost).then(b.score.total_cmp(&a.score)).then(a.kind.cmp(&b.kind))).cloned() else {
        return Plan { worker, supply_building, supply_unit, max_workers: 16, ..Plan::default() };
    };

    if style == Style::Rush {
        let steps = core.tech.iter().map(|&b| Step { at: At::Workers(6), building: b, site: Site::Main }).collect();
        let scale = if core.producer == hall { Vec::new() } else { vec![(core.producer, 3)] };
        return Plan { worker, supply_building, supply_unit, max_workers: 9, fast_workers: 0, steps, army: vec![(core.kind, 1)], scale, ..Plan::default() };
    }
    if style == Style::Simple {
        let steps = core.tech.iter().map(|&b| Step { at: At::Workers(10), building: b, site: Site::Main }).collect();
        return Plan {
            worker,
            supply_building,
            supply_unit,
            max_workers: 16,
            fast_workers: if fast { 10 } else { 0 },
            steps,
            army: vec![(core.kind, 1)],
            ..Plan::default()
        };
    }

    // ---- The army ----
    let best = ground[0].score;
    let mut chosen: Vec<Candidate> = ground.iter().filter(|c| c.score * 10.0 >= best * 4.0).take(4).cloned().collect();
    if !chosen.iter().any(|c| c.kind == core.kind) {
        chosen.push(core.clone());
    }
    if !chosen.iter().any(|c| c.hits_air) {
        // Something has to be able to shoot up.
        let mut up: Vec<&Candidate> = all.iter().filter(|c| c.hits_air).collect();
        if up.iter().any(|c| plain(c)) {
            up.retain(|c| plain(c));
        }
        up.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.kind.cmp(&b.kind)));
        if let Some(c) = up.first() {
            chosen.push((*c).clone());
        }
    }
    let sum: f64 = chosen.iter().map(|c| c.score).sum();
    let army: Vec<(usize, u32)> = chosen.iter().map(|c| (c.kind, ((c.score / sum * 20.0).round() as u32).max(1))).collect();
    // Unlocked cheapest first.
    chosen.sort_by(|a, b| a.tech_cost.cmp(&b.tech_cost).then(b.score.total_cmp(&a.score)).then(a.kind.cmp(&b.kind)));

    // A healer, if the faction has one: a unit with no attack that heals.
    let mut have = f.owned.clone();
    have.extend(chosen.iter().flat_map(|c| c.tech.iter().copied()));
    let healer = f
        .units()
        .filter(|&u| g.units[u].gather.is_empty() && g.combat_kinds[u].attacks.is_empty() && g.combat_kinds[u].abilities.iter().any(|a| matches!(a.rules, AbilityRules::Heal { .. })))
        .filter_map(|u| f.producer(u).map(|p| (u, p)))
        .min_by_key(|&(u, p)| (f.cost_of(&f.unit_tech(u, p, &have)), u));
    let mut healer_tech: Vec<usize> = Vec::new();
    if let Some((u, p)) = healer {
        // Its buildings count from the opening unit's alone, since it goes up early.
        let mut early = f.owned.clone();
        early.extend(core.tech.iter().copied());
        healer_tech = f.unit_tech(u, p, &early);
    }
    // One for every six supply of army.
    let support: Vec<(usize, u32)> = healer.iter().map(|&(u, _)| (u, 6)).collect();

    // ---- Research: whatever improves the army, best value first ----
    struct Res {
        id: String,
        building: usize,
        value: f64,
    }
    let improves = |unit: usize, id: &str| g.combat_kinds[unit].research.iter().any(|r| r.0 == id) || g.combat_kinds[unit].abilities.iter().any(|a| a.research.as_deref() == Some(id));
    let mut research: Vec<Res> = Vec::new();
    for b in f.buildings() {
        for r in &g.building_kinds[b].research {
            let benefit: u32 = army.iter().filter(|(u, _)| improves(*u, &r.id)).map(|(_, s)| *s).sum::<u32>() + support.iter().filter(|(u, _)| improves(*u, &r.id)).count() as u32 * 2;
            if benefit > 0 {
                research.push(Res { id: r.id.clone(), building: b, value: benefit as f64 / total(r.cost).max(1) as f64 });
            }
        }
    }
    research.sort_by(|a, b| b.value.total_cmp(&a.value).then(a.id.cmp(&b.id)));

    // ---- The buildings, in order ----
    // Each entry goes up at the next worker count on the timetable.
    let mut queue: Vec<usize> = Vec::new();
    let mut have = f.owned.clone();
    let add = |queue: &mut Vec<usize>, have: &mut BTreeSet<usize>, bs: Vec<usize>| {
        for b in bs {
            have.insert(b);
            queue.push(b);
        }
    };
    let hall_army = core.producer == hall;
    // The opening unit's buildings, and a second place to make it.
    let first = f.needs(&core.tech, &have);
    add(&mut queue, &mut have, first);
    if !hall_army {
        queue.push(core.producer);
    }
    // Then the rest of the army's, cheapest first, with the healer's and the
    // buildings for the best research fitted in after the second unit.
    let mut lab_added = false;
    let labs = |queue: &mut Vec<usize>, have: &mut BTreeSet<usize>, most: usize| {
        for r in research.iter().take(most) {
            let extra = f.needs(&[r.building], have);
            // Only a building that's cheap to add from here.
            if f.cost_of(&extra) <= 250 {
                for b in extra {
                    have.insert(b);
                    queue.push(b);
                }
            }
        }
    };
    let heal = f.needs(&healer_tech, &have);
    add(&mut queue, &mut have, heal);
    for (i, c) in chosen.iter().enumerate() {
        let tech = f.needs(&c.tech, &have);
        add(&mut queue, &mut have, tech);
        if i >= 1 && !lab_added {
            labs(&mut queue, &mut have, 3);
            lab_added = true;
        }
    }
    labs(&mut queue, &mut have, 8);
    // A third place to make the opening unit.
    if !hall_army {
        queue.push(core.producer);
    }
    // The timetable, in workers. A side whose main building makes its army takes a
    // second one first, for production as much as for income.
    let timetable: &[usize] = if hall_army { &[11, 16, 20, 23, 26, 29, 32, 35, 38, 41, 44] } else { &[10, 12, 16, 21, 23, 26, 28, 31, 35, 38, 41, 44] };
    let mut steps: Vec<Step> = queue.iter().zip(timetable).map(|(&b, &w)| Step { at: At::Workers(w), building: b, site: Site::Main }).collect();
    let expansions: &[usize] = if hall_army { &[10, 28, 40] } else { &[18, 34, 44] };
    for (i, &w) in expansions.iter().enumerate() {
        steps.push(Step { at: At::Workers(w), building: hall, site: Site::Expansion });
        if hall_army && i == 0 {
            // And another at home later, for more production.
            steps.push(Step { at: At::Workers(24), building: hall, site: Site::Main });
        }
    }
    // Energy, if anything planned costs any.
    let energy_building: Option<usize> = f.buildings().filter(|&b| g.building_kinds[b].on_node == Some(Resource::Energy)).min_by_key(|&b| (total(g.building_kinds[b].cost), b));
    let wants_energy = chosen.iter().any(|c| c.uses_energy) || support.iter().any(|(u, _)| g.units[*u].cost.energy > 0) || queue.iter().any(|&b| g.building_kinds[b].cost.energy > 0);
    if let (Some(e), true) = (energy_building, wants_energy) {
        for w in [if hall_army { 13 } else { 14 }, 26, 38] {
            steps.push(Step { at: At::Workers(w), building: e, site: Site::Energy });
        }
    }
    // A building that shoots at the ground, if there is one: two early, in front
    // of the base nearest the enemy, and more when the enemy's army is ahead.
    let defense = f
        .buildings()
        .filter(|&b| g.building_combat[b].attacks.iter().any(|a| a.targets != Targets::Air))
        .min_by_key(|&b| (f.cost_of(&f.needs(&[b], &f.owned)), b));
    if let Some(d) = defense
        && f.needs(&[d], &have).len() == 1
    {
        for w in [16, 18] {
            steps.push(Step { at: At::Workers(w), building: d, site: Site::Defense });
        }
    }
    steps.sort_by_key(|s| match s.at {
        At::Workers(w) => w,
        At::Time(t) => t as usize,
    });

    // More production when money piles up: the buildings that make the army.
    let mut scale: Vec<(usize, usize)> = Vec::new();
    for c in &chosen {
        if !scale.iter().any(|s| s.0 == c.producer) {
            scale.push((c.producer, if c.producer == core.producer { 6 } else { 3 }));
        }
    }

    // Against invisibility: the cheapest building that detects, one per base, and
    // whatever it needs first.
    let mut detection: Vec<(usize, Count)> = Vec::new();
    if let Some(d) = f.buildings().filter(|&b| g.building_combat[b].detects).min_by_key(|&b| (f.cost_of(&f.needs(&[b], &f.owned)), b)) {
        let needs = f.needs(&[d], &f.owned);
        detection.extend(needs.iter().filter(|&&b| b != d).map(|&b| (b, Count::One)));
        detection.push((d, Count::PerBase));
    }

    Plan {
        worker,
        supply_building,
        supply_unit,
        max_workers: 48,
        fast_workers: if fast { 16 } else { 0 },
        steps,
        army,
        changes: Vec::new(),
        support,
        adapt: true,
        research: true,
        scale,
        detection,
        defense: defense.map(|d| (d, 5)),
        energy_building,
        hall: Some(hall),
    }
}

/// Bot v4's plan: a full one, changed. It has no timetable (its buildings are
/// chosen as the match goes: see `build::v4`), so the steps go, and with them
/// the two buildings that shoot it put up early whoever the enemy was. Every
/// unit that casts and doesn't fight goes with the army, not just a healer.
/// And a unit that only fights in another form is one to make like any other, as is one
/// that another turns into.
pub fn plan4(g: &Game, faction: usize) -> Plan {
    let mut plan = plan_with(g, faction, Style::Full, true);
    plan.steps.clear();
    plan.max_workers = 70;
    for u in (0..g.units.len()).filter(|&u| g.units[u].faction == faction) {
        let ck = &g.combat_kinds[u];
        let caster = g.units[u].gather.is_empty() && ck.attacks.is_empty() && ck.abilities.iter().any(|a| a.rules.mana() > 0);
        let trained = (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&u));
        if caster && trained && !plan.support.iter().any(|s| s.0 == u) {
            // One for every twelve supply of army.
            plan.support.push((u, 12));
        }
    }
    (plan.army, plan.changes) = split_changes(g, std::mem::take(&mut plan.army));
    plan
}

/// Whether a research improves a unit: one of its numbers, or an ability of its.
pub fn improves(g: &Game, unit: usize, research: &str) -> bool {
    g.combat_kinds[unit].research.iter().any(|r| r.0 == research) || g.combat_kinds[unit].abilities.iter().any(|a| a.research.as_deref() == Some(research))
}

/// The unit that turns into this one for a price, if that's how it's made: nothing trains
/// it, it doesn't turn back, and no research has to come first. (Bot v4 leaves what does
/// need one, the Lurker, alone.)
pub fn made_from(g: &Game, kind: usize) -> Option<usize> {
    changed_from(g, kind).filter(|c| !c.1).map(|c| c.0)
}

/// That, and whether it takes a research.
fn changed_from(g: &Game, kind: usize) -> Option<(usize, bool)> {
    let faction = g.units[kind].faction;
    let turns = |a: usize, b: usize| g.combat_kinds[a].abilities.iter().find(|x| matches!(&x.rules, AbilityRules::Transform { into } if into.contains(&b)));
    if total(g.units[kind].cost) == 0 {
        return None;
    }
    let (from, a) = (0..g.units.len()).filter(|&k| k != kind && g.units[k].faction == faction).find_map(|k| turns(k, kind).map(|a| (k, a)))?;
    let trained = (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&kind));
    (!trained && turns(kind, from).is_none()).then(|| (from, a.research.is_some()))
}

/// An army's units and shares as they're to be trained: the share of one that another turns
/// into goes to that one, and is written down beside it as (from, into, share).
pub fn split_changes(g: &Game, army: Vec<(usize, u32)>) -> (Vec<(usize, u32)>, Vec<(usize, usize, u32)>) {
    let mut trained: Vec<(usize, u32)> = Vec::new();
    let mut changes = Vec::new();
    for (kind, share) in army {
        let first = made_from(g, kind);
        if let Some(from) = first {
            changes.push((from, kind, share));
        }
        let kind = first.unwrap_or(kind);
        match trained.iter_mut().find(|t| t.0 == kind) {
            Some(t) => t.1 += share,
            None => trained.push((kind, share)),
        }
    }
    (trained, changes)
}

/// What a unit is worth in resources: with what it was before, for one that another turned
/// into. A form a unit switches to for free is worth what the unit is; something that can't be bought is priced by its strength.
pub fn worth(g: &Game, kind: usize) -> u32 {
    let own = total(g.units[kind].cost);
    if own > 0 {
        return own + changed_from(g, kind).map_or(0, |(from, _)| total(g.units[from].cost));
    }
    let from = (0..g.units.len())
        .filter(|&k| total(g.units[k].cost) > 0 && g.combat_kinds[k].abilities.iter().any(|a| matches!(&a.rules, AbilityRules::Transform { into } if into.contains(&kind))))
        .map(|k| total(g.units[k].cost))
        .min();
    from.unwrap_or((kind_power(g, kind) / 5).max(10) as u32)
}

/// How well one kind of unit does against another for the same money, from 0
/// (does them no harm) to 1000 (destroys them and isn't hurt): the share of the
/// enemy's health it removes, marked down by half the share of its own it loses.
/// Found by trying it: two practice fights on open ground, with the tactical
/// layer running this player's side.
pub fn efficiency(base: &Game, me: u8, mine: usize, theirs: usize) -> u32 {
    efficiency_work(base, me, mine, theirs, false)()
}

/// The same, from practice fights that come out alike whichever player asks
/// (`Duel::run`): bot v4's.
pub fn efficiency_even(base: &Game, me: u8, mine: usize, theirs: usize) -> u32 {
    efficiency_work(base, me, mine, theirs, true)()
}

/// That, set up and still to be worked out: on any thread, since it has its
/// two practice fights to itself.
fn efficiency_work(base: &Game, me: u8, mine: usize, theirs: usize, even: bool) -> impl FnOnce() -> u32 + Send + 'static {
    let (cm, ce) = (worth(base, mine), worth(base, theirs));
    let budget = cm.max(ce).max(600);
    let (mut nm, mut ne) = ((budget / cm).clamp(1, 36), (budget / ce).clamp(1, 36));
    // If one side hit the limit, the other is cut to the same money.
    let spent = (nm * cm).min(ne * ce);
    nm = (spent / cm).max(1).min(nm);
    ne = (spent / ce).max(1).min(ne);
    let (first, second) = if me == 1 { ([(mine, nm)], [(theirs, ne)]) } else { ([(theirs, ne)], [(mine, nm)]) };
    let duels = [0, 1].map(|trial| Duel::new(base, &first, &second, me, trial, Switches { even, ..Switches::default() }));
    move || {
        let mut sum = 0;
        for duel in duels {
            let r = duel.run();
            let (kept, theirs_left) = if me == 1 { (r.health[0], r.health[1]) } else { (r.health[1], r.health[0]) };
            sum += (1000 - theirs_left.min(1000)) * (500 + kept.min(1000) / 2) / 1000;
        }
        sum / 2
    }
}

/// How well one kind of unit does against a whole mixed army, on the same
/// scale. A unit can do well against each kind in an army taken one at a time
/// and still be no use against them together (Zerglings against Marines with a
/// few Firebats among them), and what wins a small fight can lose a big one
/// (Vultures against Siege Tanks), so bot v1 tries the unit against the mix
/// itself, at about the size of the enemy's army, with the tactical layer
/// running both sides as it would in the match.
///
/// `mix` is unit kinds with weights; `budget` is what the enemy's side of the
/// trial costs. This side gets the same money's worth, or the same supply's
/// worth for when it's supply that's short, or as far from the one to the
/// other as `by_supply` says, in hundredths.
pub fn efficiency_mix(base: &Game, me: u8, mine: usize, mix: &[(usize, i64)], budget: u32, by_supply: u32) -> u32 {
    mix_trial(base, me, mine, mix, budget, by_supply).map_or(0, |trial| mix_score(trial.run()))
}

/// The fight `efficiency_mix` tries. `None` with nothing to try it against,
/// which scores nothing.
fn mix_trial(base: &Game, me: u8, mine: usize, mix: &[(usize, i64)], budget: u32, by_supply: u32) -> Option<Trial> {
    use crate::fight::{Side, SimUnit};
    use autorts_sim::terrain::{Pos, TILE};
    let cm = worth(base, mine).max(1);
    let weight: i64 = mix.iter().map(|m| m.1).sum::<i64>().max(1);
    let mut theirs: Vec<(usize, u32)> = mix
        .iter()
        .map(|&(k, w)| {
            let c = worth(base, k).max(1) as i64;
            (k, ((budget as i64 * w / weight + c / 2) / c).clamp(0, 40) as u32)
        })
        .filter(|t| t.1 > 0)
        .collect();
    if theirs.is_empty() {
        let &(k, _) = mix.first()?;
        theirs.push((k, 1));
    }
    let spent: u32 = theirs.iter().map(|&(k, n)| n * worth(base, k)).sum();
    let supply: u32 = theirs.iter().map(|&(k, n)| n * base.units[k].supply2.max(1)).sum();
    let nm = ((spent * (100 - by_supply) / cm + supply * by_supply / base.units[mine].supply2.max(1)) / 100).clamp(1, 60);
    let rows = |units: &[(usize, u32)], x: i32| -> Side {
        let mut side = Side::default();
        let mut i = 0;
        for &(kind, n) in units {
            for _ in 0..n {
                side.units.push(SimUnit { kind, pos: Pos::new(x * TILE + (i / 8) * TILE * 2 / 3, 16 * TILE + (i % 8) * TILE * 2 / 3), hp: base.max_hp(kind) });
                i += 1;
            }
        }
        side
    };
    Trial::new(base, me, &rows(&[(mine, nm)], 20), &rows(&theirs, 36), 30, true, false)
}

/// And how it scores, by how that fight came out.
fn mix_score(p: Prediction) -> u32 {
    let killed = p.theirs_lost as u64 * 1000 / (p.theirs as u64).max(1);
    let kept = 1000 - (p.mine_lost as u64 * 1000 / (p.mine as u64).max(1)).min(1000);
    (killed.min(1000) * (500 + kept / 2) / 1000) as u32
}

/// An army to make, and what has to be built for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    /// Unit kinds and their shares.
    pub army: Vec<(usize, u32)>,
    /// The buildings still needed, grouped by the unit they're for, cheapest
    /// group first, requirements first within a group.
    pub tech: Vec<Vec<usize>>,
}

/// What an army's chosen by, where it's chosen by mixes (`Composer::compose_mixes`).
#[derive(Clone, Debug, Default)]
pub struct Wanted {
    /// The enemy's kinds as seen, by worth, and what its whole army's reckoned to be worth.
    pub seen: Vec<(usize, i64)>,
    pub foe_worth: f64,
    /// What there is of the army that will still be there when what's chosen is made, by worth;
    /// what there'll be to spend on it; and how many ticks that's for. (With nothing said of
    /// what's to spend, an army from nothing with every building there is.)
    pub have: Vec<(usize, f64)>,
    pub spend: f64,
    pub ticks: u32,
    /// How many of each kind of building there are, going up ones too.
    pub places: Vec<f64>,
    /// How far it's supply that's short and not money, in hundredths.
    pub by_supply: u32,
}

/// How much of the enemy's army is taken to be other than what's been seen: this much worth, and
/// this part of what hasn't been. (Guesses.)
const GUESS: f64 = 150.0;
const GUESS_OF_UNSEEN: f64 = 0.35;

/// A trial against a mixed army: this side's unit, the enemy's kinds and their
/// shares, the size of the trial, and how far it's by supply.
type MixTrial = (usize, Vec<(usize, i64)>, u32, u32);

/// Chooses the army again once the enemy's has been seen.
pub struct Composer {
    me: u8,
    /// Every fighting unit the faction can train.
    candidates: Vec<Candidate>,
    /// Practice fights already tried: (mine, theirs) to efficiency.
    tried: BTreeMap<(usize, usize), u32>,
    /// The enemy kinds the last choice was made against.
    against: Vec<usize>,
    /// Every unit that could be trained, with how well it does against the enemy's
    /// army as last seen (0 to 1), best first.
    pub ranked: Vec<(usize, f64)>,
    /// Whether the likeliest units are tried against the enemy's army as a whole
    /// (see `efficiency_mix`), not just kind by kind. (Bot v0 doesn't.)
    pub mixed: bool,
    /// Those trials: (mine, the enemy's kinds and their shares in quarters, the
    /// size of the trial, how far by supply).
    tried_mix: BTreeMap<MixTrial, u32>,
    /// What the enemy's army is reckoned to be worth, for the size of the
    /// trials; and how far it's supply this side is short of, not money, in
    /// hundredths.
    pub enemy_worth: u32,
    pub by_supply: u32,
    /// Whether the kind-by-kind practice fights are ones that come out alike
    /// whichever player asks (`efficiency_even`). Bot v4's are, so that the two
    /// bots of a match between equals are told the same.
    pub even: bool,
    /// Whether the enemy has anything that flies and fights to make. (Bot v4
    /// sets it: against a side with nothing in the air, nothing's kept to
    /// shoot up at it.)
    pub air_threat: bool,
    /// Trials still to run before the army can be chosen. A trial takes long
    /// enough to notice (a twentieth of a second or so), so with `mixed` only
    /// one is run at a time, and `compose` says nothing till they're all done:
    /// ask again in a moment.
    pub pending: bool,
    /// Whether a trial is asked about on one call and its answer used on the
    /// next (bot v4's are), so it can be run meanwhile on a helper thread
    /// (`fight::use_helpers`) and doesn't hold a tick up. With `mixed`, one is
    /// still asked about at a time, so the army's chosen one call later than
    /// it would be. Without (a player's automated buildings below bot v5), four are asked
    /// about a call, where on the spot they're all tried at the first.
    pub asks_ahead: bool,
    /// The units to choose among, where it isn't every one: what the buildings a person has
    /// handed over can make now.
    pub among: Option<BTreeSet<usize>>,
    /// The trials asked about and not yet answered for.
    asked: BTreeMap<(usize, usize), Answer<u32>>,
    asked_mix: BTreeMap<MixTrial, Answer<u32>>,
    /// The table it chooses by, where it chooses by mixes of units (`by_mixes`, `compose_mixes`)
    /// and not by one unit at a time (`compose`).
    pub mixes: Option<Mixes>,
}

impl Composer {
    pub fn new(g: &Game, me: u8) -> Composer {
        Composer::with(g, me, false)
    }

    /// `forms`: whether units that only fight in another form are among those
    /// to choose from (bot v4's are).
    pub fn with(g: &Game, me: u8, forms: bool) -> Composer {
        let faction = g.player(me).faction;
        let owned: BTreeSet<usize> = (0..g.building_kinds.len()).filter(|&k| g.building_kinds[k].faction == faction && g.building_kinds[k].start_count > 0).collect();
        let f = Facts { g, faction, owned, forms, helpers: false };
        Composer { mixes: None, me, candidates: f.units().filter_map(|k| f.candidate(k)).collect(), tried: BTreeMap::new(), against: Vec::new(), ranked: Vec::new(), mixed: false, tried_mix: BTreeMap::new(), asks_ahead: false, among: None, asked: BTreeMap::new(), asked_mix: BTreeMap::new(), enemy_worth: 0, by_supply: 0, even: false, air_threat: true, pending: false }
    }

    /// One that chooses by mixes of units (see `mixes`), healers and casters among them.
    pub fn by_mixes(g: &Game, me: u8) -> Composer {
        let mut c = Composer::with(g, me, true);
        c.even = true;
        let faction = g.player(me).faction;
        let owned: BTreeSet<usize> = (0..g.building_kinds.len()).filter(|&k| g.building_kinds[k].faction == faction && g.building_kinds[k].start_count > 0).collect();
        let f = Facts { g, faction, owned, forms: true, helpers: true };
        c.candidates = f.units().filter_map(|k| f.candidate(k)).collect();
        c.mixes = Some(Mixes::new(me, c.candidates.iter().map(|c| c.kind).collect()));
        c
    }

    /// The enemy's army as it may be: what's been seen of it, and for what hasn't, an army as
    /// this side's own deck might make it (the units that take the least to unlock the most of
    /// it), since every deck has much the same kinds of thing in it. Before anything's been seen
    /// it's all that; an overpowered card of this side's own shows against it in the first
    /// minute.
    fn foe(&self, g: &Game, w: &Wanted) -> Vec<(usize, f64)> {
        let seen: f64 = w.seen.iter().map(|s| s.1 as f64).sum();
        let unseen = (w.foe_worth - seen).max(0.0);
        let guess = GUESS + GUESS_OF_UNSEEN * unseen;
        let usual: Vec<(usize, f64)> = self.candidates.iter().filter(|c| c.fights).map(|c| (c.kind, 1.0 / (1.0 + c.tech_cost as f64 / 300.0))).collect();
        let all: f64 = usual.iter().map(|u| u.1).sum::<f64>().max(1e-9);
        let mut out: BTreeMap<usize, f64> = w.seen.iter().map(|s| (s.0, s.1 as f64 / (seen + guess))).collect();
        for (k, u) in usual {
            *out.entry(k).or_default() += u / all * guess / (seen + guess);
        }
        // (The most of it first, and of two there's as much of, the dearer, then this side's own
        // and by their place in their own faction's list: never by the kinds' numbers alone,
        // which go by whose faction was read first.)
        let own: BTreeSet<usize> = self.candidates.iter().map(|c| c.kind).collect();
        let mut out: Vec<(usize, f64)> = out.into_iter().collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then(worth(g, b.0).cmp(&worth(g, a.0))).then(own.contains(&b.0).cmp(&own.contains(&a.0))).then(a.0.cmp(&b.0)));
        let sum: f64 = out.iter().map(|o| o.1).sum::<f64>().max(1e-9);
        out.into_iter().map(|(k, v)| (k, v / sum)).collect()
    }

    /// What a mix costs besides its units, as things stand (see `Terms`).
    fn terms(&self, g: &Game, w: &Wanted, foe: &[(usize, f64)], built: &BTreeSet<usize>) -> Terms {
        let dear = |k: usize| worth(g, k).max(1) as f64 / g.units[k].supply2.max(1) as f64;
        let have: Vec<f64> = self.candidates.iter().map(|c| w.have.iter().filter(|h| h.0 == c.kind).map(|h| h.1).sum()).collect();
        let has: f64 = have.iter().sum();
        let makes: Vec<f64> = self
            .candidates
            .iter()
            .map(|c| {
                let trained = made_from(g, c.kind).unwrap_or(c.kind);
                worth(g, c.kind) as f64 * g.building_kinds[c.producer].slots as f64 * w.ticks as f64 / g.units[trained].build_ticks.max(1) as f64
            })
            .collect();
        let mut prices: Vec<f64> = g.building_kinds.iter().map(|b| total(b.cost) as f64).collect();
        if self.among.is_some() {
            // (Where nothing's put up, what the places there are can't make is money not spent.)
            for (c, m) in self.candidates.iter().zip(&makes) {
                prices[c.producer] = *m;
            }
        }
        let open: Vec<bool> = self.candidates.iter().map(|c| self.among.as_ref().is_none_or(|a| a.contains(&c.kind))).collect();
        Terms {
            kept: if has > 0.0 && w.spend > 0.0 { has / (has + w.spend) } else { 0.0 },
            have: have.iter().map(|h| h / has.max(1e-9)).collect(),
            money: if w.spend > 0.0 { has + w.spend } else { 0.0 },
            needs: self.candidates.iter().map(|c| if self.among.is_some() { Vec::new() } else { c.tech.iter().copied().filter(|b| !built.contains(b)).collect() }).collect(),
            ready: self.candidates.iter().zip(&open).map(|(c, &open)| open && (self.among.is_some() || c.tech.iter().all(|b| built.contains(b)))).collect(),
            prices,
            makers: self.candidates.iter().map(|c| c.producer).collect(),
            places: w.places.clone(),
            makes,
            dear: self.candidates.iter().map(|c| dear(c.kind)).collect(),
            foe_dear: 1.0 / foe.iter().map(|&(k, s)| s / dear(k)).sum::<f64>().max(1e-9),
            short: w.by_supply as f64 / 100.0,
            open,
            fights: self.candidates.iter().map(|c| c.fights).collect(),
        }
    }

    /// The army to make, by the mixes tried so far, and what it still needs built: one round of
    /// trying more of them, too. `None` till there's enough to go by.
    pub fn compose_mixes(&mut self, g: &Game, w: &Wanted, built: &BTreeSet<usize>) -> Option<Composition> {
        let foe = self.foe(g, w);
        let terms = self.terms(g, w, &foe, built);
        let mut first: Vec<usize> = (0..self.candidates.len()).collect();
        first.sort_by(|&a, &b| self.candidates[b].score.total_cmp(&self.candidates[a].score).then(a.cmp(&b)));
        self.against = w.seen.iter().map(|s| s.0).collect();
        let mixes = self.mixes.as_mut()?;
        mixes.go_on(g, &Now { foe, foe_worth: w.foe_worth, terms, first });
        self.pending = !mixes.knows_enough();
        if self.pending {
            return None;
        }
        let (army, beside) = (&mixes.thought.army, &mixes.thought.beside);
        // (What's no use at all beside the rest leaves the army as much the weaker as it's a
        // part of it, which here is three tenths.)
        self.ranked = beside.iter().filter(|b| self.candidates[b.0].fights).map(|&(i, v)| (self.candidates[i].kind, ((v - 0.7) / 0.3).max(0.0))).collect();
        // By supply, as the build layer has its shares.
        let by: Vec<(usize, f64)> = army.iter().enumerate().filter(|a| *a.1 > 0.01).map(|(i, &a)| (i, a * g.units[self.candidates[i].kind].supply2.max(1) as f64 / worth(g, self.candidates[i].kind).max(1) as f64)).collect();
        let sum: f64 = by.iter().map(|b| b.1).sum::<f64>().max(1e-9);
        let wanted: Vec<usize> = by.iter().map(|b| b.0).filter(|&i| mixes.thought.added[i] > 0.0).collect();
        let shares: Vec<(usize, u32)> = by.iter().map(|&(i, s)| (self.candidates[i].kind, ((s / sum * 100.0).round() as u32).max(1))).collect();
        let tech = self.missing_for(g, wanted, built);
        Some(Composition { army: shares, tech })
    }

    /// The buildings these candidates still need, the cheapest to unlock first.
    fn missing_for(&self, g: &Game, mut order: Vec<usize>, built: &BTreeSet<usize>) -> Vec<Vec<usize>> {
        let missing = |i: usize| -> u32 { self.candidates[i].tech.iter().filter(|b| !built.contains(b)).map(|&b| total(g.building_kinds[b].cost)).sum() };
        order.sort_by_key(|&i| (missing(i), i));
        let mut listed: Vec<usize> = Vec::new();
        let mut tech: Vec<Vec<usize>> = Vec::new();
        for i in order {
            let group: Vec<usize> = self.candidates[i].tech.iter().copied().filter(|b| !built.contains(b) && !listed.contains(b)).collect();
            if !group.is_empty() {
                listed.extend(group.iter().copied());
                tech.push(group);
            }
        }
        tech
    }

    /// The army to make against what's been seen of the enemy's (`mix`: unit kinds
    /// and the strength seen of each), and the buildings it needs that aren't in
    /// `built` (standing, started or on the list). `finished` is the buildings that
    /// are up. `None` while nothing's been seen, or if nothing can hurt it.
    pub fn compose(&mut self, g: &Game, mix: &[(usize, i64)], built: &BTreeSet<usize>, finished: &BTreeSet<usize>) -> Option<Composition> {
        // The kinds that make up most of it: up to four, each a tenth or more.
        let all: i64 = mix.iter().map(|m| m.1).sum();
        let main: Vec<(usize, i64)> = mix.iter().copied().filter(|m| m.1 * 10 >= all).take(4).collect();
        let weight: i64 = main.iter().map(|m| m.1).sum();
        if weight <= 0 {
            return None;
        }
        self.against = main.iter().map(|m| m.0).collect();
        let mut scored: Vec<(f64, usize)> = Vec::new();
        // The best of what can be made already, so production never waits on a
        // building: (efficiency, candidate).
        let mut ready: Option<(f64, usize)> = None;
        self.ranked.clear();
        // Kind by kind first.
        // (Asked about ahead of time, a trial still has to be set up on the
        // spot, which takes a few thousandths of a second: four at a time.)
        let mut work = if self.mixed {
            1
        } else if self.asks_ahead {
            4
        } else {
            usize::MAX
        };
        self.pending = false;
        let mut effs: Vec<f64> = Vec::new();
        let out = |k: usize, among: &Option<BTreeSet<usize>>| among.as_ref().is_some_and(|a| !a.contains(&k));
        for c in &self.candidates {
            let mut eff = 0.0;
            if out(c.kind, &self.among) {
                effs.push(0.0);
                continue;
            }
            for &(theirs, w) in &main {
                let me = self.me;
                let key = (c.kind, theirs);
                if !self.tried.contains_key(&key) {
                    if self.asks_ahead {
                        // Asked about on an earlier call: here's the answer.
                        // Otherwise it's asked about now, if nothing else was.
                        let Some(answer) = self.asked.remove(&key) else {
                            if work > 0 {
                                work -= 1;
                                self.asked.insert(key, ask_for(efficiency_work(g, me, c.kind, theirs, self.even)));
                            }
                            self.pending = true;
                            continue;
                        };
                        self.tried.insert(key, answer.take());
                    } else if work == 0 {
                        self.pending = true;
                        continue;
                    } else {
                        work -= 1;
                    }
                }
                let even = self.even;
                let e = *self.tried.entry(key).or_insert_with(|| efficiency_work(g, me, c.kind, theirs, even)());
                eff += e as f64 / 1000.0 * w as f64 / weight as f64;
            }
            effs.push(eff);
        }
        if self.pending {
            return None;
        }
        if self.mixed {
            // Then the likeliest five, and the likeliest two that can be made
            // already, against the enemy's army as a whole (its shares to the
            // nearest quarter).
            let mix: Vec<(usize, i64)> = main.iter().map(|&(k, w)| (k, (w * 4 + weight / 2) / weight)).filter(|m| m.1 > 0).collect();
            let mut order: Vec<usize> = (0..effs.len()).collect();
            order.sort_by(|&a, &b| effs[b].total_cmp(&effs[a]).then(a.cmp(&b)));
            let mut worst: f64 = 1.0;
            // (The trial's as big as the enemy's army, in three sizes.)
            let budget = if self.enemy_worth >= 3200 { 4000 } else if self.enemy_worth >= 1800 { 2400 } else { 1200 };
            let by_supply = self.by_supply;
            let mut ready_tried = 0;
            for (rank, &i) in order.iter().enumerate() {
                let c = &self.candidates[i];
                if out(c.kind, &self.among) {
                    continue;
                }
                let is_ready = c.tech.iter().all(|b| finished.contains(b));
                // (The likeliest five, and the likeliest two that can be made already.)
                let try_ready = is_ready && ready_tried < 2;
                if try_ready {
                    ready_tried += 1;
                }
                if (rank < 5 || try_ready) && !mix.is_empty() {
                    if self.tried_mix.len() > 600 {
                        self.tried_mix.clear();
                    }
                    // (Trials asked about for an army the enemy no longer has.)
                    if self.asked_mix.len() > 40 {
                        self.asked_mix.clear();
                    }
                    let me = self.me;
                    let key = (c.kind, mix.clone(), budget, by_supply);
                    if !self.tried_mix.contains_key(&key) {
                        if self.asks_ahead {
                            let Some(answer) = self.asked_mix.remove(&key) else {
                                if work > 0 {
                                    work -= 1;
                                    let trial = mix_trial(g, me, c.kind, &mix, budget, by_supply);
                                    self.asked_mix.insert(key, ask_for(move || trial.map_or(0, |trial| mix_score(trial.run()))));
                                }
                                self.pending = true;
                                continue;
                            };
                            self.tried_mix.insert(key.clone(), answer.take());
                        } else if work == 0 {
                            self.pending = true;
                            continue;
                        } else {
                            work -= 1;
                        }
                    }
                    let e = *self.tried_mix.entry(key).or_insert_with(|| efficiency_mix(g, me, c.kind, &mix, budget, by_supply));
                    effs[i] = e as f64 / 1000.0;
                    worst = worst.min(effs[i]);
                } else {
                    // (The rest weren't likely anyway: no better than the worst tried.)
                    effs[i] = effs[i].min(worst);
                }
            }
            if self.pending {
                return None;
            }
        }
        for (i, c) in self.candidates.iter().enumerate() {
            let eff = effs[i];
            if out(c.kind, &self.among) {
                continue;
            }
            self.ranked.push((c.kind, eff));
            // Marked down for what would have to be built first.
            let missing: u32 = c.tech.iter().filter(|b| !built.contains(b)).map(|&b| total(g.building_kinds[b].cost)).sum();
            scored.push((eff * eff / (1.0 + missing as f64 / 1000.0), i));
            if c.tech.iter().all(|b| finished.contains(b)) && ready.is_none_or(|r| eff * eff > r.0) {
                ready = Some((eff * eff, i));
            }
        }
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        self.ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let best = scored.first()?.0;
        if best < 0.01 {
            return None;
        }
        // (Tried and left out, 2026-12-22, bot v5 against itself on drafted decks. Up to six
        // kinds from about a third as good as the best, none over 45%, a fifth that shoots up,
        // and a unit of the next building's always among them: 10.2 cards made for 9.5 and
        // 21% of the army in rares for 18%, but 45.5% of 112 matches, +-2.6, with an army a
        // tenth smaller at ten minutes. Only the best of each building that's up besides
        // these, a second kind beside one that's over half, and a fifth more for what's
        // chosen already: 48.7%, +-3.4, with no more cards made; and for a person's automated
        // buildings 52.2% of 224, +-1.9. The bot's two both kept the last 15% of its supply
        // for units at least 60% as good as the best, too.)
        let mut chosen: Vec<(f64, usize)> = scored.into_iter().filter(|s| s.0 * 2.0 >= best).take(4).collect();
        if let Some(r) = ready
            && r.0 > 0.0
            && !chosen.iter().any(|c| c.1 == r.1)
        {
            chosen.push(r);
        }
        let sum: f64 = chosen.iter().map(|s| s.0).sum();
        let mut army: Vec<(usize, u32)> = chosen.iter().map(|&(s, i)| (self.candidates[i].kind, ((s / sum * 20.0).round() as u32).max(1))).collect();
        // Something that can shoot up, in case: a sixth of the army, from what can
        // be made already.
        if self.air_threat && !chosen.iter().any(|c| self.candidates[c.1].hits_air) {
            let up = self.candidates.iter().filter(|c| c.hits_air && !out(c.kind, &self.among) && c.tech.iter().all(|b| finished.contains(b))).max_by(|a, b| a.score.total_cmp(&b.score).then(b.kind.cmp(&a.kind)));
            if let Some(c) = up {
                let shares: u32 = army.iter().map(|a| a.1).sum();
                army.push((c.kind, (shares / 5).max(1)));
            }
        }
        // What they need, cheapest to unlock first.
        let tech = self.missing_for(g, chosen.iter().map(|c| c.1).collect(), built);
        Some(Composition { army, tech })
    }

    /// The army that looks best among these units by their numbers alone, for before
    /// anything's been seen of the enemy's: up to four that can hit the ground, each at least
    /// two fifths as good as the best, and one that can shoot up if none of them does.
    pub fn by_numbers(&self, g: &Game, among: &BTreeSet<usize>) -> Vec<(usize, u32)> {
        // (What had to be built for it doesn't count: these can all be made.)
        let of = |c: &Candidate| c.score * (1.0 + c.tech_cost as f64 / 1000.0);
        let mut can: Vec<&Candidate> = self.candidates.iter().filter(|c| c.fights && among.contains(&c.kind)).collect();
        can.sort_by(|a, b| of(b).total_cmp(&of(a)).then(a.kind.cmp(&b.kind)));
        let ground = |c: &Candidate| crate::tactics::forms(g, c.kind).iter().chain([&c.kind]).any(|&f| g.combat_kinds[f].attacks.iter().any(|a| a.targets != Targets::Air));
        let mut chosen: Vec<&Candidate> = can.iter().copied().filter(|c| ground(c)).take(4).collect();
        let best = chosen.first().map_or(0.0, |c| of(c));
        chosen.retain(|c| of(c) * 5.0 >= best * 2.0);
        if !chosen.iter().any(|c| c.hits_air) {
            chosen.extend(can.iter().copied().find(|c| c.hits_air));
        }
        let sum: f64 = chosen.iter().map(|c| of(c)).sum();
        chosen.iter().map(|c| (c.kind, ((of(c) / sum * 20.0).round() as u32).max(1))).collect()
    }

    /// The building that trains a unit kind.
    pub fn producer(&self, kind: usize) -> Option<usize> {
        self.candidates.iter().find(|c| c.kind == kind).map(|c| c.producer)
    }

    /// Everything that has to be built before a unit can be trained, beyond
    /// what the side starts with: requirements first.
    pub fn tech_for(&self, unit: usize) -> Option<&[usize]> {
        self.candidates.iter().find(|c| c.kind == unit).map(|c| c.tech.as_slice())
    }

    /// Every unit that fights and could be trained.
    pub fn fighters(&self) -> impl Iterator<Item = usize> + '_ {
        self.candidates.iter().filter(|c| c.fights).map(|c| c.kind)
    }

    /// Whether it's to be asked every round, twice a second, and not only when the army's
    /// chosen again (every ten).
    pub fn at_work(&self) -> bool {
        self.pending || self.mixes.is_some()
    }

    /// How well the best unit does that could be made with these buildings
    /// finished, and the best of all, against the enemy's army as last seen.
    pub fn ready_and_best(&self, finished: &BTreeSet<usize>) -> (f64, f64) {
        if let Some(m) = &self.mixes {
            // (Squared, as an army half as strong does far less than half as well.)
            return (m.thought.ready * m.thought.ready, 1.0);
        }
        let ready = self.ranked.iter().filter(|r| self.candidates.iter().any(|c| c.kind == r.0 && c.tech.iter().all(|b| finished.contains(b)))).map(|r| r.1).fold(0.0, f64::max);
        (ready, self.ranked.first().map_or(0.0, |r| r.1))
    }

    /// The enemy unit kinds the army was last chosen against.
    pub fn against(&self) -> &[usize] {
        &self.against
    }
}

/// The plan, written out with names, to read.
pub fn describe(g: &Game, plan: &Plan) -> String {
    let b = |k: usize| g.building_kinds[k].name.clone();
    let u = |k: usize| g.world.kinds[k].name.clone();
    let mut out = String::new();
    out += &format!("worker: {} (up to {}{})\n", u(plan.worker), plan.max_workers, if plan.fast_workers > 0 { format!(", nothing but workers until {}", plan.fast_workers) } else { String::new() });
    let supply: Vec<String> = plan.supply_building.map(b).into_iter().chain(plan.supply_unit.map(u)).collect();
    out += &format!("supply: {}\n", supply.join(", "));
    out += "buildings, by worker count:\n";
    for s in &plan.steps {
        let at = match s.at {
            At::Workers(w) => format!("{w:>3}"),
            At::Time(t) => format!("{t} s"),
        };
        let site = match s.site {
            Site::Main => "",
            Site::Expansion => " (expansion)",
            Site::Energy => " (on energy)",
            Site::Defense => " (in front)",
        };
        out += &format!("  {at}  {}{site}\n", b(s.building));
    }
    let shares: u32 = plan.army.iter().map(|a| a.1).sum::<u32>().max(1);
    out += &format!("army, by supply: {}\n", plan.army.iter().map(|(k, s)| format!("{} {}%", u(*k), s * 100 / shares)).collect::<Vec<_>>().join(", "));
    for (k, per) in &plan.support {
        out += &format!("and one {} for every {per} supply of army\n", u(*k));
    }
    if plan.research {
        out += "research: whatever improves the army most for its cost\n";
    }
    if !plan.scale.is_empty() {
        out += &format!("more production when money piles up: {}\n", plan.scale.iter().map(|(k, n)| format!("{} (up to {n})", b(*k))).collect::<Vec<_>>().join(", "));
    }
    if let Some((d, n)) = plan.defense {
        out += &format!("when the enemy's army is ahead: {} (up to {n})\n", b(d));
    }
    if !plan.detection.is_empty() {
        out += &format!("when the enemy shows invisibility: {}\n", plan.detection.iter().map(|(k, c)| format!("{}{}", b(*k), if *c == Count::PerBase { " at each base" } else { "" })).collect::<Vec<_>>().join(", "));
    }
    out
}
