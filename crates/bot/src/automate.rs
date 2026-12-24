//! Automated buildings: the player hands a building over to the bot, which then
//! chooses what it makes, as its own build layer would (Henry's wishlist, after
//! the first playtest).
//!
//! From bot v5 it is the bot's own build layer that runs them, limited to what's
//! been handed over: `build::v4::handed`, which says how. What follows is how it
//! was before, and still is for the bots below.
//!
//! Each automated building keeps its production slots full, with no waiting line
//! (so money isn't tied up):
//! - **Supply** first, if it makes the faction's supply unit and supply is about
//!   to run short.
//! - **Workers**, if it makes them and there are fewer than the bases can use: in
//!   every slot of a building that makes nothing else, otherwise in one slot (two
//!   while the economy is young).
//! - **The army**, in the bot's mix: worked out from the faction's data at first,
//!   and chosen again to suit the enemy's army once that's been seen (see
//!   `planner::Composer`), with a healer for every six supply of army.
//! - **Research**, for a building that makes no units: whatever improves the army
//!   most for its cost.
//!
//! It spends only what isn't promised to buildings the player has ordered.
//! Nothing here builds anything: supply buildings, production and tech stay the
//! player's to place.

use std::collections::BTreeSet;

use autorts_sim::data::{Cost, Resource};
use autorts_sim::game::{Game, Job};
use autorts_sim::terrain::TILE;

use crate::build::{Builder, Plan};
use crate::intel::Intel;
use crate::planner::{Composer, Composition, Style, improves, plan, plan4};

#[cfg(test)]
mod tests;

pub struct Automation {
    player: u8,
    /// The buildings handed over.
    pub buildings: BTreeSet<u32>,
    plan: Plan,
    composer: Composer,
    /// Bot v5's build layer, from its level on.
    builder: Option<Box<Builder>>,
}

impl Automation {
    /// For a side whose tactical layer is of that `level`, and thinks on that player's ticks
    /// (`Bot::think_on`).
    pub fn new(g: &Game, player: u8, level: u8, turn: u8) -> Automation {
        let faction = g.player(player).faction;
        let builder = (level >= 5).then(|| {
            // (It draws nothing by chance, so its seed's no matter.)
            let mut b = Builder::new(g, player, plan4(g, faction), 1);
            b.turn = turn;
            b.set_level(g, level);
            b.set_mixed(true);
            Box::new(b)
        });
        Automation { player, buildings: BTreeSet::new(), plan: plan(g, faction, Style::Full), composer: Composer::new(g, player), builder }
    }

    /// Whether the trials for choosing the army are asked about ahead of time
    /// (see `Composer::asks_ahead`): four each half second, and the army chosen
    /// when they're all answered. Till then it goes on making what it was
    /// making.
    pub fn set_asks_ahead(&mut self, on: bool) {
        self.composer.asks_ahead = on;
        if let Some(b) = self.builder.as_mut() {
            b.set_asks_ahead(on);
        }
    }

    /// What it's about, in a line, for logs.
    pub fn says(&self, g: &Game) -> String {
        self.builder.as_ref().map_or(String::new(), |b| format!("automated {}: {}", self.buildings.len(), b.describe_state(g)))
    }

    /// The army it makes now: unit kinds and their shares.
    pub fn army(&self) -> &[(usize, u32)] {
        self.builder.as_ref().map_or(&self.plan.army, |b| &b.plan.army)
    }

    fn afford(&self, g: &Game, c: Cost) -> bool {
        let r = g.promised(self.player);
        g.player(self.player).can_afford(Cost { matter: c.matter + r.matter, energy: c.energy + r.energy })
    }

    /// Workers the bases can use: two per matter patch near a finished main
    /// building, three per working energy building.
    fn worker_target(&self, g: &Game) -> usize {
        let p = self.player;
        let wk = self.plan.worker;
        let mut n = 0;
        for b in g.buildings.iter().filter(|b| b.owner == p && b.complete && g.building_kinds[b.kind].trains.contains(&wk)) {
            let c = g.building_center(b);
            n += 2 * g
                .nodes
                .iter()
                .filter(|nd| nd.resource == Resource::Matter && nd.remaining_milli > 0)
                .filter(|nd| {
                    let (x, y, w, h) = nd.rect;
                    let px = ((x * TILE) + (w * TILE) / 2, (y * TILE) + (h * TILE) / 2);
                    autorts_sim::terrain::Pos::new(px.0, px.1).dist(c) < 11 * TILE as i64
                })
                .count();
        }
        (n + 3 * self.energy_buildings(g)).min(self.plan.max_workers)
    }

    fn energy_buildings(&self, g: &Game) -> usize {
        g.buildings
            .iter()
            .filter(|b| b.owner == self.player && b.complete && g.building_kinds[b.kind].on_node == Some(Resource::Energy) && b.node.is_some_and(|n| g.nodes[n].remaining_milli > 0))
            .count()
    }

    /// Supply taken by units waiting in lines.
    fn supply_queued(&self, g: &Game) -> u32 {
        g.buildings
            .iter()
            .filter(|b| b.owner == self.player)
            .flat_map(|b| b.queue.iter())
            .map(|j| if let Job::Train { kind, .. } = j { g.units[*kind].supply2 } else { 0 })
            .sum()
    }

    /// Supply on its way: buildings going up, and units being made that give it.
    fn supply_coming(&self, g: &Game) -> u32 {
        let mut n = 0;
        for b in g.buildings.iter().filter(|b| b.owner == self.player) {
            if !b.complete {
                n += g.building_kinds[b.kind].supply_provided2;
            }
            for j in b.queue.iter().chain(b.active.iter().map(|a| &a.job)) {
                if let Job::Train { kind, .. } = j {
                    n += g.units[*kind].supply_provided2;
                }
            }
        }
        n
    }

    fn making(g: &Game, b: u32, kind: usize) -> usize {
        g.building(b).map_or(0, |bd| bd.queue.iter().chain(bd.active.iter().map(|a| &a.job)).filter(|j| matches!(j, Job::Train { kind: k, .. } if *k == kind)).count())
    }

    /// Twice a second: fills the automated buildings' free slots.
    /// Which of the player's units are out on something (scouting, say): they're left to it.
    pub(crate) fn on_jobs(&mut self, ids: BTreeSet<u32>) {
        if let Some(b) = self.builder.as_mut() {
            b.on_jobs = ids;
        }
    }

    pub fn act(&mut self, g: &mut Game, intel: &Intel) {
        let tick = g.world.tick;
        let p = self.player;
        if let Some(b) = self.builder.as_mut() {
            self.buildings.retain(|&b| g.building(b).is_some_and(|bd| bd.owner == p));
            if !self.buildings.is_empty() {
                b.act_for_a_person(g, intel, &self.buildings);
            }
            return;
        }
        if !(tick + self.player as u64 * 7).is_multiple_of(12) {
            return;
        }
        self.buildings.retain(|&b| g.building(b).is_some_and(|bd| bd.owner == p));
        if self.buildings.is_empty() {
            return;
        }
        // The army, chosen again every ten seconds to suit what's been seen.
        // (Or half a second on, when the last try was waiting on trials asked
        // about ahead of time.)
        if (tick / 12).is_multiple_of(20) || self.composer.pending {
            let have: BTreeSet<usize> = g.buildings.iter().filter(|b| b.owner == p).map(|b| b.kind).collect();
            let finished: BTreeSet<usize> = g.buildings.iter().filter(|b| b.owner == p && b.complete).map(|b| b.kind).collect();
            // Only what the player's buildings can make already: building more is
            // the player's call.
            if let Some(Composition { army, .. }) = self.composer.compose(g, &intel.enemy_mix(), &have, &finished) {
                let ready: Vec<(usize, u32)> = army.into_iter().filter(|(k, _)| g.units[*k].requires.iter().all(|r| finished.contains(r))).collect();
                if !ready.is_empty() {
                    self.plan.army = ready;
                }
            }
        }
        let wk = self.plan.worker;
        let workers = g.count_units(p, wk);
        let want_workers = self.worker_target(g);
        for b in self.buildings.clone() {
            for _ in 0..4 {
                if !self.fill(g, b, workers, want_workers) {
                    break;
                }
            }
        }
    }

    /// Puts one thing in a free slot of a building. Returns whether it did.
    fn fill(&mut self, g: &mut Game, b: u32, workers: usize, want_workers: usize) -> bool {
        let p = self.player;
        let Some(bd) = g.building(b) else { return false };
        if !bd.complete {
            return false;
        }
        let k = &g.building_kinds[bd.kind];
        let slots = k.slots.max(1) as usize;
        if bd.active.len() + bd.queue.len() >= slots {
            return false;
        }
        let trains = k.trains.clone();
        let pl = g.player(p);
        let room = pl.supply_cap2.saturating_sub(pl.supply_used2 + self.supply_queued(g));
        let fits = |kind: usize| g.units[kind].supply2 <= room;

        // Supply, when it's about to run short.
        if let Some(su) = self.plan.supply_unit
            && trains.contains(&su)
        {
            let makers = g.buildings.iter().filter(|o| o.owner == p && o.complete && !g.building_kinds[o.kind].trains.is_empty()).count() as u32;
            let spare = 2 * (2 + 2 * makers);
            let max2 = (g.rules.max_supply * 2.0) as u32;
            let committed = pl.supply_used2 + self.supply_queued(g);
            let coming = self.supply_coming(g);
            if pl.supply_cap2 < max2 && committed + spare > pl.supply_cap2 + coming {
                if self.afford(g, g.units[su].cost) && g.check_train(b, su).is_ok() {
                    return g.queue_train(b, su, None).is_ok();
                }
                // Saving for it.
                return false;
            }
        }

        // Workers.
        let wk = self.plan.worker;
        if trains.contains(&wk) && workers < want_workers {
            let only_workers = trains.iter().all(|&t| t == wk || Some(t) == self.plan.supply_unit);
            let at_once = if only_workers { slots } else if workers < self.plan.fast_workers.max(12) { 2 } else { 1 };
            if Automation::making(g, b, wk) < at_once && fits(wk) {
                if !self.afford(g, g.units[wk].cost) {
                    return false;
                }
                let on_energy = g.jobs.iter().filter(|(id, r)| **r == Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == p)).count();
                let job = if on_energy < 3 * self.energy_buildings(g) { Resource::Energy } else { Resource::Matter };
                let job = (g.units[wk].gather.len() > 1).then_some(job);
                return g.queue_train(b, wk, job).is_ok();
            }
        }

        // The army: support when the army has outgrown it, then the unit furthest
        // below its share.
        let shares: Vec<(usize, u32)> = self.plan.army.iter().copied().filter(|(u, _)| trains.contains(u)).collect();
        let army_supply: u32 = self.plan.army.iter().map(|(u, _)| g.count_units(p, *u) as u32 * g.units[*u].supply2.max(1)).sum();
        for &(sk, per) in &self.plan.support {
            if trains.contains(&sk) {
                let n = g.count_units(p, sk) as u32 + Automation::making(g, b, sk) as u32;
                if (n + 1) * per * 2 <= army_supply && fits(sk) && g.check_train(b, sk).is_ok() && self.afford(g, g.units[sk].cost) {
                    return g.queue_train(b, sk, None).is_ok();
                }
            }
        }
        if !shares.is_empty() {
            let total_share: u32 = self.plan.army.iter().map(|s| s.1).sum::<u32>().max(1);
            let total = army_supply.max(1);
            let mut order: Vec<(i64, usize)> = shares
                .iter()
                .filter(|(u, _)| fits(*u) && g.check_train(b, *u).is_ok())
                .map(|&(u, share)| {
                    let have = g.count_units(p, u) as i64 * g.units[u].supply2.max(1) as i64;
                    (have * total_share as i64 - share as i64 * total as i64, u)
                })
                .collect();
            order.sort();
            // The first that can be paid for; one short of matter is waited for.
            for (_, u) in order {
                let cost = g.units[u].cost;
                if self.afford(g, cost) {
                    return g.queue_train(b, u, None).is_ok();
                }
                let r = g.promised(p);
                if g.player(p).matter() < (cost.matter + r.matter) as u64 {
                    return false;
                }
            }
            return false;
        }

        // Research, for a building that makes no units.
        if trains.is_empty() {
            let mut best: Option<(f64, String)> = None;
            for r in &k.research {
                let Ok((_, _, cost)) = g.check_research(b, &r.id) else { continue };
                let benefit: u32 =
                    self.plan.army.iter().filter(|(u, _)| improves(g, *u, &r.id)).map(|(_, s)| *s).sum::<u32>() + self.plan.support.iter().filter(|(u, _)| improves(g, *u, &r.id)).count() as u32 * 2;
                let value = benefit as f64 / (cost.matter + cost.energy).max(1) as f64;
                if benefit > 0 && best.as_ref().is_none_or(|(v, _)| value > *v) {
                    best = Some((value, r.id.clone()));
                }
            }
            if let Some((_, id)) = best {
                let Ok((_, _, cost)) = g.check_research(b, &id) else { return false };
                return self.afford(g, cost) && g.queue_research(b, &id).is_ok();
            }
        }
        false
    }
}

/// Whether a building has anything to automate: units it makes, or research.
pub fn can_automate(g: &Game, building: u32) -> bool {
    g.building(building).is_some_and(|b| {
        let k = &g.building_kinds[b.kind];
        !k.trains.is_empty() || !k.research.is_empty()
    })
}
