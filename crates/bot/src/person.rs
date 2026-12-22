//! A stand-in for a person's side, for measuring what their units look like to them: bots
//! `person4` and `person5`. The tactical layer runs the army, as it does for a person, and
//! this does the building the way one who only presses buttons might: one thing a second at
//! most, workers to sixteen a main building, supply as it runs short, the buildings that open
//! the deck up in turn and more of them as matter piles up, a main building at the next field
//! at a minute and a half, at four and at seven, and AUTOMATE on whatever trains.
//!
//! It's out-built by a bot, as a person starting out is, so its army is seldom far enough
//! ahead to go and win: that's the side of a match to judge "the AI just keeps it sitting
//! where you built it" by (Henry, 2026-12-22). `play::tests::
//! deck_battles_by_a_stand_in_player` in the client does the same with the mouse.

use autorts_sim::data::Resource;
use autorts_sim::game::Game;
use autorts_sim::world::TICKS_PER_SECOND;

use crate::build::{Builder, Site};
use crate::intel::Intel;

/// When each main building after the first is wanted, in seconds.
const HALLS_AT: [u64; 3] = [90, 240, 420];
/// How many more buildings to train at go up once everything is open.
const MOST_MORE: usize = 12;

pub struct Person {
    player: u8,
    /// Knows where buildings go. It decides nothing here.
    sites: Builder,
    /// The buildings that train fighters or that something of the army needs, the ones that
    /// need least first, and which of them have been called for.
    tiers: Vec<usize>,
    called: Vec<bool>,
    more: usize,
    for_matter: usize,
    for_energy: usize,
}

impl Person {
    pub fn new(g: &Game, player: u8, sites: Builder) -> Person {
        let faction = g.player(player).faction;
        let army = |u: &usize| g.units[*u].faction == faction && g.units[*u].gather.is_empty();
        let hall = sites.plan.hall;
        let opens = |b: usize| (0..g.units.len()).filter(army).any(|u| g.units[u].requires.contains(&b)) || g.building_kinds[b].trains.iter().any(army) || !g.building_kinds[b].research.is_empty();
        let mut tiers: Vec<usize> = (0..g.building_kinds.len()).filter(|&b| g.building_kinds[b].faction == faction && Some(b) != hall && opens(b)).collect();
        tiers.sort_by_key(|&b| (Person::depth(g, b, 0), b));
        let called = vec![false; tiers.len()];
        Person { player, sites, tiers, called, more: 0, for_matter: 0, for_energy: 0 }
    }

    /// How many buildings one after another have to be up before this one.
    fn depth(g: &Game, b: usize, so_far: usize) -> usize {
        if so_far > 8 {
            return so_far;
        }
        g.building_kinds[b].requires.iter().map(|&r| Person::depth(g, r, so_far + 1)).max().unwrap_or(so_far)
    }

    fn count(&self, g: &Game, kind: usize, done: bool) -> usize {
        g.buildings.iter().filter(|b| b.owner == self.player && b.kind == kind && (b.complete || !done)).count()
    }

    fn can_pay(&self, g: &Game, kind: usize) -> bool {
        let (m, e) = g.spendable(self.player);
        let c = g.building_kinds[kind].cost;
        m >= c.matter as u64 && e >= c.energy as u64
    }

    fn put_up(&mut self, g: &mut Game, intel: &Intel, kind: usize, site: Site) -> bool {
        self.can_pay(g, kind) && self.sites.site(g, intel, kind, site).is_some_and(|(x, y)| g.order_build(self.player, kind, x, y).is_ok())
    }

    /// Once a second: one thing. Returns the buildings to hand over to AUTOMATE.
    pub fn act(&mut self, g: &mut Game, intel: &Intel, automated: impl Fn(u32) -> bool) -> Vec<u32> {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        if !(tick + self.player as u64 * 11).is_multiple_of(sec) {
            return Vec::new();
        }
        let p = self.player;
        let s = tick / sec;
        let wk = self.sites.plan.worker;
        let Some(hall) = self.sites.plan.hall else { return Vec::new() };
        // (What trains fighters is handed over as it's done: a main building too, once there's
        // something besides workers for it to train.)
        let army: Vec<bool> = (0..g.units.len()).map(|u| u != wk && g.units[u].gather.is_empty()).collect();
        let hand: Vec<u32> = g
            .buildings
            .iter()
            .filter(|b| b.owner == p && b.complete && !automated(b.id) && g.building_kinds[b.kind].trains.iter().any(|&u| army[u]) && (b.kind != hall || self.called.first().is_some_and(|_| self.count(g, self.tiers[0], true) > 0)))
            .map(|b| b.id)
            .collect();
        if !hand.is_empty() {
            return hand;
        }
        // What units turn into, every few seconds: the first that can be paid for.
        if s.is_multiple_of(4) {
            let mine: Vec<(u32, usize)> = g.world.units.iter().filter(|u| u.owner == p && !u.hidden).map(|u| (u.id, u.kind)).collect();
            for (id, kind) in mine {
                for into in g.paid_forms(kind) {
                    if g.check_transform(id, into).is_ok() {
                        let name = g.world.kinds[into].id.clone();
                        if g.transform(id, &name).is_ok() {
                            return Vec::new();
                        }
                    }
                }
            }
        }
        let m = g.spendable(p).0;
        let halls = self.count(g, hall, false);
        if HALLS_AT.iter().filter(|&&at| s >= at).count() + 1 > halls && halls > 0 && self.put_up(g, intel, hall, Site::Expansion) {
            return Vec::new();
        }
        let pl = g.player(p);
        let max2 = (g.rules.max_supply * 2.0).round() as u32;
        let short = pl.supply_cap2 < max2 && pl.supply_cap2.saturating_sub(pl.supply_used2) <= 12;
        if let Some(depot) = self.sites.plan.supply_building
            && short
            && self.for_matter >= 2
            && self.count(g, depot, false) == self.count(g, depot, true)
            && self.put_up(g, intel, depot, Site::Main)
        {
            return Vec::new();
        }
        let up = |me: &Person, i: usize| g.building_kinds[me.tiers[i]].requires.iter().all(|&r| me.count(g, r, true) > 0);
        let next = (0..self.tiers.len()).find(|&i| !self.called[i]).filter(|&i| up(self, i));
        let trains: Vec<usize> = self.tiers.iter().copied().filter(|&b| g.building_kinds[b].trains.iter().any(|&u| army[u])).collect();
        let all = self.called.iter().all(|&c| c);
        if let Some(i) = next {
            if self.put_up(g, intel, self.tiers[i], Site::Main) {
                self.called[i] = true;
                return Vec::new();
            }
        } else if !trains.is_empty() && self.more < if all { MOST_MORE } else { 2 } && m >= if all { 200 } else { 250 } {
            // (The first, which trains the commons, every other time.)
            let kind = if self.more.is_multiple_of(2) || !all { trains[0] } else { trains[self.more / 2 % trains.len()] };
            if self.put_up(g, intel, kind, Site::Main) {
                self.more += 1;
                return Vec::new();
            }
        }
        // Workers: sixteen a main building, to forty-eight, three for matter to one for energy.
        let done = self.count(g, hall, true);
        let queued: usize = g.buildings.iter().filter(|b| b.owner == p && b.kind == hall).map(|b| b.queue.len()).sum();
        if g.count_units(p, wk) + queued < (16 * done).min(48)
            && let Some(b) = g.buildings.iter().filter(|b| b.owner == p && b.kind == hall && b.complete && b.queue.len() < 2).min_by_key(|b| (b.queue.len(), b.id)).map(|b| b.id)
        {
            let job = if self.for_matter < 4 || self.for_matter < 3 * self.for_energy + 4 { Resource::Matter } else { Resource::Energy };
            let gathers = g.units[wk].gather.len() > 1;
            if g.check_train(b, wk).is_ok() && g.queue_train(b, wk, gathers.then_some(job)).is_ok() {
                if job == Resource::Matter { self.for_matter += 1 } else { self.for_energy += 1 }
            }
        }
        Vec::new()
    }
}
