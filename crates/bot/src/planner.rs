//! Works out from a faction's data what a side can make and what it needs for it, so the bot can
//! play a faction nobody has written a build order for. Nothing here names a unit or a building:
//! it reads what each one costs, needs, trains, researches and can do.
//!
//! - **The basics** (`plan`) come straight from the data: the worker is the unit that gathers, the
//!   main building is what trains it, supply comes from whatever provides it, and energy from the
//!   building that stands on energy nodes. When and how many of each go up is for the build layer
//!   to say (`build::economy`).
//! - **Each fighting unit gets a score** (`Facts::candidate`): strength for its cost, times
//!   strength for its supply, marked down for how much has to be built before it can be made.
//!   Melee units count for less, since only some of a crowd can reach. The army a side sets out to
//!   make, with nothing known of the enemy's, is the few that score best.
//! - **The army is chosen all through the match** to suit the enemy's (`Composer`), by trying mixes
//!   of the units against it in practice fights: see `mixes`.

use std::collections::BTreeSet;

use autorts_sim::combat::AbilityRules;
use autorts_sim::data::{Resource, Targets};
use autorts_sim::game::Game;
use autorts_sim::terrain::TILE;

use crate::build::rush::Opening;
use crate::build::{Count, Plan};
use crate::intel::kind_power;

pub mod mixes;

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
}

struct Facts<'a> {
    g: &'a Game,
    faction: usize,
    /// Building kinds a side starts with.
    owned: BTreeSet<usize>,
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
        let power = |f: usize| crate::intel::attack_power(&g.combat_kinds[f].attacks, g.combat_kinds[f].health);
        crate::tactics::forms(g, kind).into_iter().filter(|&f| !g.combat_kinds[f].attacks.is_empty()).max_by_key(|&f| (power(f), std::cmp::Reverse(f)))
    }

    fn candidate(&self, kind: usize) -> Option<Candidate> {
        let g = self.g;
        let u = &g.units[kind];
        if !u.gather.is_empty() {
            return None;
        }
        let ck = &g.combat_kinds[self.arms(kind)?];
        // (What another turns into needs what that one needs as well, and has cost both.)
        let first = made_from(g, kind);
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
            hits_air: self.hits(kind, Targets::Ground),
            tech,
        })
    }

    /// A unit with no attack in any form but something it does for others or to the enemy: a
    /// healer, a caster, one that only carries an aura.
    fn helper(&self, kind: usize) -> Option<Candidate> {
        let g = self.g;
        let u = &g.units[kind];
        if !u.gather.is_empty() || self.arms(kind).is_some() || kind_power(g, kind) == 0 {
            return None;
        }
        let first = made_from(g, kind);
        let producer = self.producer(first.unwrap_or(kind))?;
        let mut tech = self.unit_tech(first.unwrap_or(kind), producer, &self.owned);
        if first.is_some() {
            let have = self.owned.iter().chain(&tech).copied().collect();
            tech.extend(self.needs(&u.requires, &have));
        }
        Some(Candidate { kind, producer, tech_cost: self.cost_of(&tech), score: 0.0, hits_air: false, tech })
    }

    fn hits_ground(&self, kind: usize) -> bool {
        self.hits(kind, Targets::Air)
    }

    /// Whether a unit has an attack for more than these, in one of its forms or another.
    fn hits(&self, kind: usize, only: Targets) -> bool {
        std::iter::once(kind).chain(crate::tactics::forms(self.g, kind)).any(|f| self.g.combat_kinds[f].attacks.iter().any(|a| a.targets != only))
    }
}

/// A side's facts, its worker and its main building. (None for a faction that has no worker.)
fn basics(g: &Game, faction: usize) -> Option<(Facts<'_>, usize, usize)> {
    let owned: BTreeSet<usize> = (0..g.building_kinds.len()).filter(|&k| g.building_kinds[k].faction == faction && g.building_kinds[k].start_count > 0).collect();
    // The worker gathers; the main building trains it.
    let worker = (0..g.units.len()).filter(|&k| g.units[k].faction == faction && !g.units[k].gather.is_empty()).max_by_key(|&k| (g.units[k].start_count, std::cmp::Reverse(k)))?;
    let trains_worker = |b: &usize| g.building_kinds[*b].faction == faction && g.building_kinds[*b].trains.contains(&worker);
    let hall = (0..g.building_kinds.len()).filter(trains_worker).max_by_key(|&b| (owned.contains(&b), std::cmp::Reverse(b)))?;
    Some((Facts { g, faction, owned }, worker, hall))
}

/// Whether a unit fights as it is, and not only in another form. (One that doesn't isn't one to
/// open with, or to make before the enemy's army has been seen, unless there's nothing else:
/// whether it's worth making is for the practice fights to say.)
fn plain(g: &Game, c: &Candidate) -> bool {
    !g.combat_kinds[c.kind].attacks.is_empty()
}

/// The fighters that can hit the ground, best first; and of those the one that takes the least
/// to unlock.
fn ground_fighters(f: &Facts, all: &[Candidate]) -> Option<(Vec<Candidate>, Candidate)> {
    let mut ground: Vec<Candidate> = all.iter().filter(|c| f.hits_ground(c.kind)).cloned().collect();
    if ground.iter().any(|c| plain(f.g, c)) {
        ground.retain(|c| plain(f.g, c));
    }
    ground.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.kind.cmp(&b.kind)));
    let first = ground.iter().min_by(|a, b| a.tech_cost.cmp(&b.tech_cost).then(b.score.total_cmp(&a.score)).then(a.kind.cmp(&b.kind)))?.clone();
    Some((ground, first))
}

/// The fighter a faction has soonest, for `build::rush`.
pub fn opening(g: &Game, faction: usize) -> Option<Opening> {
    let (f, ..) = basics(g, faction)?;
    let all: Vec<Candidate> = f.units().filter_map(|k| f.candidate(k)).collect();
    let (_, first) = ground_fighters(&f, &all)?;
    Some(Opening { unit: first.kind, producer: first.producer, tech: first.tech })
}

/// What a faction makes and what it makes it with, worked out from its data. The army is what to
/// set out with, before anything's been seen of the enemy's.
pub fn plan(g: &Game, faction: usize) -> Plan {
    let Some((f, worker, hall)) = basics(g, faction) else { return Plan::default() };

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

    // The army: the best few, the one that takes the least to unlock always among them, so
    // there's something to defend with early.
    let all: Vec<Candidate> = f.units().filter_map(|k| f.candidate(k)).collect();
    let Some((ground, first)) = ground_fighters(&f, &all) else {
        return Plan { worker, supply_building, supply_unit, ..Plan::default() };
    };
    let best = ground[0].score;
    let mut chosen: Vec<Candidate> = ground.iter().filter(|c| c.score * 10.0 >= best * 4.0).take(4).cloned().collect();
    if !chosen.iter().any(|c| c.kind == first.kind) {
        chosen.push(first);
    }
    if !chosen.iter().any(|c| c.hits_air) {
        // Something has to be able to shoot up.
        let mut up: Vec<&Candidate> = all.iter().filter(|c| c.hits_air).collect();
        if up.iter().any(|c| plain(g, c)) {
            up.retain(|c| plain(g, c));
        }
        up.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.kind.cmp(&b.kind)));
        if let Some(c) = up.first() {
            chosen.push((*c).clone());
        }
    }
    let sum: f64 = chosen.iter().map(|c| c.score).sum();
    let army: Vec<(usize, u32)> = chosen.iter().map(|c| (c.kind, ((c.score / sum * 20.0).round() as u32).max(1))).collect();
    let (army, changes) = split_changes(g, army);

    // A building that shoots at the ground, if there is one.
    let defense = f
        .buildings()
        .filter(|&b| g.building_combat[b].attacks.iter().any(|a| a.targets != Targets::Air))
        .min_by_key(|&b| (f.cost_of(&f.needs(&[b], &f.owned)), b));
    // Against invisibility: the cheapest building that detects, one per base, and
    // whatever it needs first.
    let mut detection: Vec<(usize, Count)> = Vec::new();
    if let Some(d) = f.buildings().filter(|&b| g.building_combat[b].detects).min_by_key(|&b| (f.cost_of(&f.needs(&[b], &f.owned)), b)) {
        let needs = f.needs(&[d], &f.owned);
        detection.extend(needs.iter().filter(|&&b| b != d).map(|&b| (b, Count::One)));
        detection.push((d, Count::PerBase));
    }
    let energy_building = f.buildings().filter(|&b| g.building_kinds[b].on_node == Some(Resource::Energy)).min_by_key(|&b| (total(g.building_kinds[b].cost), b));

    Plan { worker, supply_building, supply_unit, army, changes, detection, defense, energy_building, hall: Some(hall) }
}

/// Whether a research improves a unit: one of its numbers, or an ability of its.
pub fn improves(g: &Game, unit: usize, research: &str) -> bool {
    g.combat_kinds[unit].research.iter().any(|r| r.0 == research) || g.combat_kinds[unit].abilities.iter().any(|a| a.research.as_deref() == Some(research))
}

/// The unit that turns into this one for a price, if that's how it's made: nothing trains
/// it, it doesn't turn back, and no research has to come first. (What does need one, the
/// Lurker, is left alone.)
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

/// An army to make, and what has to be built for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    /// Unit kinds and their shares.
    pub army: Vec<(usize, u32)>,
    /// The buildings still needed, grouped by the unit they're for, cheapest
    /// group first, requirements first within a group.
    pub tech: Vec<Vec<usize>>,
}

/// For choosing by trying mixes: with this much of the enemy's army seen before and lost sight of,
/// half of what isn't known of it now is taken to be that again.
const PAST_COUNTS: f64 = 600.0;
/// How many ticks a building that's put up for the army has to pay for itself in
/// (`Means::later`).
pub const PAYS_IN_TICKS: f64 = (180 * autorts_sim::world::TICKS_PER_SECOND) as f64;
/// How much of the army shoots up, against an enemy that could have something that flies and
/// hasn't shown it.
const UP_SHARE: f64 = 0.12;

/// Chooses the army to suit the enemy's, by trying mixes of a side's units (see `mixes`).
#[derive(Clone)]
pub struct Composer {
    me: u8,
    /// Every unit the faction can make that fights, or helps those that do.
    candidates: Vec<Candidate>,
    /// Every unit that could be trained, with how much money spent on it does beside the army
    /// that's been chosen, best first (`mixes::Search::beside`).
    pub ranked: Vec<(usize, f64)>,
    /// What the enemy's army is reckoned to be worth, for the size of the
    /// trials; and how far it's supply this side is short of, not money, in
    /// hundredths.
    pub enemy_worth: u32,
    pub by_supply: u32,
    /// Whether the enemy has anything that flies and fights to make. (Against a side with nothing
    /// in the air, nothing's kept to shoot up at it.)
    pub air_threat: bool,
    /// There are still too few trials to go by, and `compose` says nothing: ask again in a moment.
    pub pending: bool,
    /// The units to choose among, where it isn't every one: what the buildings a person has
    /// handed over can make now.
    pub among: Option<BTreeSet<usize>>,
    /// The search for the best mix of them, and what it goes by besides what `compose` is told.
    pub search: mixes::Search,
    pub means: Means,
}

/// How much of the plan is always what can be made as things stand, however much better what
/// waits on a building would be. (Zerg against Zerglings planned nothing but Mutalisks, which
/// those can't hit, and had 51 fighters from the sixth minute to the ninth while the enemy went
/// from 113 to 158.)
const LEAST_NOW: f64 = 0.3;

/// What a side has to make its army with, for choosing by trying mixes.
#[derive(Clone, Debug)]
pub struct Means {
    /// Its army, by what each kind of it is worth.
    pub army: Vec<(usize, u32)>,
    /// It's too small yet for units that can't fight by themselves.
    pub small: bool,
    /// What it will have to spend for as long as a building should have paid for itself in.
    pub later: u32,
    /// How much of the enemy's army what's known of it can be, from 0 to 1; and what it's been
    /// seen with before, by worth, the longer ago the less.
    pub seen: f64,
    pub past: Vec<(usize, u32)>,
    /// How many places there are to make units in, by kind of building, with those going up.
    /// (Empty, and they're not counted.)
    pub places: Vec<u32>,
    /// How many of them are up, and what there'll be a tick to spend over the next while, with
    /// what's in the bank.
    pub up: Vec<u32>,
    pub soon: f64,
    /// How many mixes to try a round. With none, a round's only for taking the answers there are.
    pub trials: usize,
}

impl Default for Means {
    fn default() -> Means {
        Means { army: Vec::new(), small: false, later: 0, seen: 1.0, past: Vec::new(), places: Vec::new(), up: Vec::new(), soon: 0.0, trials: 1 }
    }
}

impl Composer {
    pub fn new(g: &Game, me: u8) -> Composer {
        let faction = g.player(me).faction;
        let owned: BTreeSet<usize> = (0..g.building_kinds.len()).filter(|&k| g.building_kinds[k].faction == faction && g.building_kinds[k].start_count > 0).collect();
        let f = Facts { g, faction, owned };
        let candidates: Vec<Candidate> = f.units().filter_map(|k| f.candidate(k).or_else(|| f.helper(k))).collect();
        let search = mixes::Search::new(g, me, candidates.iter().map(|c| c.kind).collect());
        Composer { me, candidates, ranked: Vec::new(), among: None, enemy_worth: 0, by_supply: 0, air_threat: true, pending: false, search, means: Means::default() }
    }

    /// A mix of the candidates by supply, which is how the army's trained.
    fn by_supply(&self, g: &Game, mix: &[f64]) -> Vec<(usize, u32)> {
        let supply = |i: usize| mix[i] * g.units[self.candidates[i].kind].supply2.max(1) as f64 / worth(g, self.candidates[i].kind).max(1) as f64;
        let sum: f64 = (0..mix.len()).map(supply).sum();
        (0..mix.len()).filter(|&i| mix[i] > 0.01).map(|i| (self.candidates[i].kind, ((supply(i) / sum * 100.0).round() as u32).max(1))).collect()
    }

    /// The best army there is, whatever there are the places to make it in: unit kinds and
    /// their shares of the supply. (Nothing, till enough has been tried.)
    pub fn best_army(&self, g: &Game) -> Option<Vec<(usize, u32)>> {
        Some(self.by_supply(g, self.search.best.as_ref()?))
    }

    /// The army to make against what's been seen of the enemy's (`mix`: unit kinds and what's
    /// been seen of each, by worth), and the buildings it needs that aren't in `built` (standing,
    /// started or on the list). `finished` is the buildings that are up.
    ///
    /// It's one round of the search, asked for every half second, and `None` till a few mixes have
    /// been tried.
    pub fn compose(&mut self, g: &Game, mix: &[(usize, i64)], built: &BTreeSet<usize>, finished: &BTreeSet<usize>) -> Option<Composition> {
        let n = self.candidates.len();
        let known: f64 = mix.iter().map(|m| m.1 as f64).sum();
        let seen = if known > 0.0 { self.means.seen.clamp(0.0, 1.0) } else { 0.0 };
        let mut enemy: mixes::Mix = mix.iter().map(|m| (m.0, m.1 as f64 / known.max(1.0) * seen)).collect();
        if seen < 1.0 {
            // The rest of it's taken to be what it's had before, and what this side could have
            // in its place: an army of everything in its own deck that fights.
            let past: f64 = self.means.past.iter().map(|p| p.1 as f64).sum();
            let as_before = past / (past + PAST_COUNTS);
            enemy.extend(self.means.past.iter().map(|&(k, w)| (k, w as f64 / past.max(1.0) * as_before * (1.0 - seen))));
            enemy.extend(self.search.stand_in().into_iter().map(|(k, w)| (k, w * (1.0 - as_before) * (1.0 - seen))));
        }
        let mine = g.player(self.me).faction;
        let enemy = mixes::whole_by(&enemy, |k| (g.units[k].faction == mine, k));
        let can: Vec<bool> = self.candidates.iter().map(|c| self.among.as_ref().is_none_or(|a| a.contains(&c.kind)) && (!self.means.small || crate::intel::fights(g, c.kind))).collect();
        // (What a person makes where nothing's been handed over goes on being made as it has been.)
        let there = |k: usize| self.means.army.iter().filter(|a| a.0 == k).map(|a| a.1 as f64).sum::<f64>();
        let others: Vec<f64> = self.candidates.iter().zip(&can).map(|(c, can)| if *can { 0.0 } else { there(c.kind) }).collect();
        let theirs: f64 = others.iter().sum();
        let wanted = mixes::Wanted {
            size: self.enemy_worth as f64,
            can,
            others: (theirs > 0.0).then(|| others.iter().map(|o| o / theirs).collect()),
            ready: self.candidates.iter().map(|c| c.tech.iter().all(|b| finished.contains(b))).collect(),
            coming: self.candidates.iter().map(|c| c.tech.iter().all(|b| built.contains(b))).collect(),
            missing: self.candidates.iter().map(|c| c.tech.iter().copied().filter(|b| !built.contains(b)).collect()).collect(),
            prices: g.building_kinds.iter().map(|b| total(b.cost) as f64).collect(),
            to_spend: self.means.later as f64,
            made_at: self.candidates.iter().map(|c| (c.producer, worth(g, c.kind) as f64 / g.units[made_from(g, c.kind).unwrap_or(c.kind)].build_ticks.max(1) as f64)).collect(),
            slots: g.building_kinds.iter().map(|b| b.slots as f64).collect(),
            places: self.means.places.iter().map(|&n| n as f64).collect(),
            up: self.means.up.iter().map(|&n| n as f64).collect(),
            soon: self.means.soon,
            a_tick: self.means.later as f64 / PAYS_IN_TICKS,
            by_supply: self.by_supply as f64 / 100.0,
            their_supply: enemy.iter().map(|&(k, w)| w * g.units[k].supply2.max(1) as f64 / worth(g, k).max(1) as f64).sum(),
            enemy,
        };
        self.search.round(g, &wanted, self.means.trials);
        let search = &self.search;
        let has = |x: f64| x > 0.01;
        self.ranked = search.beside.clone();
        self.pending = search.known() < n + 4;
        let chosen = (!self.pending).then(|| {
            // What to make next with what's up, and, in the shares they'd have, the units the
            // best army has that need something built.
            let best = search.best.clone()?;
            let Some(next) = &search.next else { return Some(best) };
            let later: Vec<f64> = (0..n).map(|i| if !wanted.ready[i] && search.steady(i) { best[i] } else { 0.0 }).collect();
            let waits: f64 = later.iter().sum();
            let part = if waits > 1.0 - LEAST_NOW { (1.0 - LEAST_NOW) / waits } else { 1.0 };
            let (later, waits): (Vec<f64>, f64) = (later.iter().map(|l| l * part).collect(), waits * part);
            let mut now = next.clone();
            // Something that can shoot up, in case, if the enemy could have what flies and hasn't
            // been seen with it: of what can be made, the one that does best beside the rest.
            let flown = wanted.enemy.iter().any(|&(k, w)| w > 0.02 && g.world.kinds[k].flies());
            if self.air_threat && !flown && !(0..n).any(|i| self.candidates[i].hits_air && now[i] > UP_SHARE / 2.0) {
                let up = search.beside.iter().find_map(|b| (0..n).find(|&i| self.candidates[i].kind == b.0 && self.candidates[i].hits_air && wanted.ready[i]));
                if let Some(up) = up {
                    now.iter_mut().for_each(|x| *x *= 1.0 - UP_SHARE);
                    now[up] += UP_SHARE;
                }
            }
            Some((0..n).map(|i| now[i] * (1.0 - waits) + later[i]).collect::<Vec<f64>>())
        });
        let chosen = chosen??;
        let army = self.by_supply(g, &chosen);
        let missing = |i: usize| -> u32 { wanted.missing[i].iter().map(|&b| total(g.building_kinds[b].cost)).sum() };
        let mut order: Vec<usize> = (0..n).filter(|&i| has(chosen[i])).collect();
        order.sort_by_key(|&i| (missing(i), i));
        let mut listed: Vec<usize> = Vec::new();
        let mut tech: Vec<Vec<usize>> = Vec::new();
        for i in order {
            let group: Vec<usize> = wanted.missing[i].iter().copied().filter(|b| !listed.contains(b)).collect();
            if !group.is_empty() {
                listed.extend(group.iter().copied());
                tech.push(group);
            }
        }
        (!army.is_empty()).then_some(Composition { army, tech })
    }

    /// The army that looks best among these units by their numbers alone, for before
    /// anything's been seen of the enemy's: up to four that can hit the ground, each at least
    /// two fifths as good as the best, and one that can shoot up if none of them does.
    pub fn by_numbers(&self, g: &Game, among: &BTreeSet<usize>) -> Vec<(usize, u32)> {
        // (What had to be built for it doesn't count: these can all be made.)
        let of = |c: &Candidate| c.score * (1.0 + c.tech_cost as f64 / 1000.0);
        let mut can: Vec<&Candidate> = self.candidates.iter().filter(|c| among.contains(&c.kind)).collect();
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
}
