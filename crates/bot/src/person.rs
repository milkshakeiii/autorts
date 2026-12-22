//! A stand-in for a person's side, for measuring what their units look like to them: bots
//! `person4` and `person5`. The tactical layer runs the army, as it does for a person, and
//! this does the building the way one who only presses buttons might: one thing a second at
//! most, workers before anything to sixteen a main building, supply as it runs short, the
//! buildings that open the deck up in turn as the workers grow, and more of them as matter
//! piles up and those there are all busy, a main building at the next field at a minute and a
//! half, at four and at seven, and AUTOMATE on whatever trains fighters or researches.
//!
//! It's slow and simple, but it isn't foolish: it was until 2026-12-22. It put up every
//! building it could pay for before its fifth worker (with the cheap ones of Two paths it had
//! four workers till two minutes in), where the main building trains the fighters it never put
//! up more of them and filled the line of each with its own workers, it never handed over a
//! Workshop, and it sent every fourth worker for energy with a thousand of it in the bank.
//!
//! With bot v5's AUTOMATE it now beats bot v4 six times in ten (59.8% of 112 matches on one
//! seed and 62.5% of 112 on another, +-4 each). That says nothing of how a person would do:
//! it acts every second and forgets nothing. It's the side of a match to judge "the AI just
//! keeps it sitting where you built it" by (Henry, 2026-12-22). `play::tests::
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
/// The first of the buildings that open the deck up goes up with this many workers; one that
/// needs another first with so many more for each it needs, and of several as deep each with
/// a few more than the one before.
const FIRST_AT: usize = 8;
const DEEPER_AT: usize = 7;
const NEXT_AT: usize = 3;

pub struct Person {
    player: u8,
    /// Knows where buildings go. It decides nothing here.
    sites: Builder,
    /// The buildings that train fighters or that something of the army needs, the ones that
    /// need least first, and which of them have been called for.
    tiers: Vec<usize>,
    /// How many workers there are before each goes up.
    at: Vec<usize>,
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
        let depths: Vec<usize> = tiers.iter().map(|&b| Person::depth(g, b, 0)).collect();
        let at = (0..tiers.len()).map(|i| FIRST_AT + DEEPER_AT * depths[i] + NEXT_AT * depths[..i].iter().filter(|&&d| d == depths[i]).count()).collect();
        Person { player, sites, tiers, at, called, more: 0, for_matter: 0, for_energy: 0 }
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
        // (What trains fighters or researches is handed over as it's done: a main building too,
        // once there's something besides workers for it to train.)
        let army: Vec<bool> = (0..g.units.len()).map(|u| u != wk && g.units[u].gather.is_empty()).collect();
        let useful = |b: usize| g.building_kinds[b].trains.iter().any(|&u| army[u]) || !g.building_kinds[b].research.is_empty();
        let hand: Vec<u32> = g
            .buildings
            .iter()
            .filter(|b| b.owner == p && b.complete && !automated(b.id) && useful(b.kind) && (b.kind != hall || self.called.first().is_some_and(|_| self.count(g, self.tiers[0], true) > 0)))
            .map(|b| b.id)
            .collect();
        if !hand.is_empty() {
            return hand;
        }
        // What units turn into, every few seconds: the first that can be paid for. (From bot v5
        // AUTOMATE sees to it.)
        if self.sites.level < 5 && s.is_multiple_of(4) {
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
        let (m, e) = g.spendable(p);
        // Energy in heaps and no matter: some of those on energy are sent for matter.
        if s.is_multiple_of(10) && e >= 300 && m * 3 < e {
            let on: Vec<u32> = g.jobs.iter().filter(|(id, r)| **r == Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == p)).map(|(id, _)| *id).collect();
            for &id in on.iter().skip(2).take(3) {
                g.set_job(id, Resource::Matter);
            }
        }
        // Workers come first, to sixteen a main building and forty-eight in all: one being made
        // and one in line. (AUTOMATE makes them where it has the main buildings.)
        let halls = self.count(g, hall, false);
        let done = self.count(g, hall, true);
        let workers = g.count_units(p, wk);
        let idle = g.buildings.iter().filter(|b| b.owner == p && b.kind == hall && b.complete && !automated(b.id) && b.queue.len() + b.active.len() < 2).min_by_key(|b| (b.queue.len() + b.active.len(), b.id)).map(|b| (b.id, b.queue.len() + b.active.len()));
        let room = g.player(p).supply_cap2 >= g.player(p).supply_used2 + g.units[wk].supply2;
        if workers < (16 * done).min(48)
            && room
            && let Some((b, line)) = idle
        {
            let job = if e >= 200 && e > m { Resource::Matter } else if self.for_matter < 3 * self.for_energy + 8 { Resource::Matter } else { Resource::Energy };
            let gathers = g.units[wk].gather.len() > 1;
            if g.check_train(b, wk).is_ok() && (line == 0 || m >= 2 * g.units[wk].cost.matter as u64) {
                if g.queue_train(b, wk, gathers.then_some(job)).is_ok() {
                    if job == Resource::Matter { self.for_matter += 1 } else { self.for_energy += 1 }
                    return Vec::new();
                }
            } else if line == 0 {
                // (It waits for the money.)
                return Vec::new();
            }
        }
        if HALLS_AT.iter().filter(|&&at| s >= at).count() + 1 > halls && halls > 0 && self.put_up(g, intel, hall, Site::Expansion) {
            return Vec::new();
        }
        let pl = g.player(p);
        let max2 = (g.rules.max_supply * 2.0).round() as u32;
        // (With a fifth of it left, or room for three; and more than one at a time as it grows.)
        let short = pl.supply_cap2 < max2 && pl.supply_cap2.saturating_sub(pl.supply_used2) <= (pl.supply_cap2 / 5).max(6);
        if let Some(depot) = self.sites.plan.supply_building
            && short
            && self.count(g, depot, false) - self.count(g, depot, true) < 1 + pl.supply_cap2 as usize / 100
            && self.put_up(g, intel, depot, Site::Main)
        {
            return Vec::new();
        }
        let up = |me: &Person, i: usize| g.building_kinds[me.tiers[i]].requires.iter().all(|&r| me.count(g, r, true) > 0);
        let next = (0..self.tiers.len()).find(|&i| !self.called[i]).filter(|&i| up(self, i));
        let mut trains: Vec<usize> = self.tiers.iter().copied().filter(|&b| g.building_kinds[b].trains.iter().any(|&u| army[u])).collect();
        if trains.is_empty() && g.building_kinds[hall].trains.iter().any(|&u| army[u]) {
            trains.push(hall);
        }
        let all = self.called.iter().all(|&c| c);
        let busy = g.buildings.iter().filter(|b| b.owner == p && trains.contains(&b.kind)).all(|b| b.complete && !b.active.is_empty());
        if let Some(i) = next.filter(|&i| workers >= self.at[i]) {
            if self.put_up(g, intel, self.tiers[i], Site::Main) {
                self.called[i] = true;
                return Vec::new();
            }
        } else if !trains.is_empty() && busy && self.more < if all { MOST_MORE } else { 2 } && m >= if all { 200 } else { 250 } {
            // (The first, which trains the commons, every other time.)
            let kind = if self.more.is_multiple_of(2) || !all { trains[0] } else { trains[self.more / 2 % trains.len()] };
            if self.put_up(g, intel, kind, Site::Main) {
                self.more += 1;
                return Vec::new();
            }
        }
        Vec::new()
    }
}
