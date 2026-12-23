//! AUTOMATE, bot v5's way: the buildings a person has handed over, run as bot v5 runs its
//! own. The choice of army, the units others turn into, research and the money kept back for
//! it, and waiting for a dear unit are all the bot's own code, limited to those buildings
//! (`Builder::only`). What's here is what's different about their being a person's:
//!
//! - **Nothing's put up.** Where a building goes, and whether there's to be one, is the
//!   person's to say, so the army is chosen from what the buildings handed over can make as
//!   things stand, and a lack of supply is only mended where one of them makes a unit that
//!   gives it.
//! - **What the person has made by hand counts**: fighters toward the army's shares, the
//!   research worth having and how many healers there are to be, workers toward how many are
//!   wanted, a unit that detects as the one that's needed.
//! - **Nobody else's work is moved about.** The bot shifts its workers between matter and
//!   energy as it needs them. A person's stay where they were put: only the ones made here
//!   are told where to go.
//! - **It's told nothing by the tactical layer**, which has no build layer to advise on a
//!   person's side (`Tactics::advises`), so how much army is wanted goes by what's been seen
//!   of the enemy's.
//!
//! The old way (`automate`, for levels below 5) had a chooser of its own that ranked units
//! nobody could make yet. When all it had chosen were such, the buildings stood idle: in one
//! match eleven of fourteen did for two and a half minutes, with 1,400 matter in the bank
//! (2026-12-22).

use super::*;

/// With one place at a main building for workers and fighters both, the first dozen workers
/// come first, and then the army's kept worth as much as the rest of them.
const FIRST_WORKERS: usize = 12;

/// Energy or matter is piling up when there's more of it than the army would take in this
/// many seconds, at the rate matter's coming in.
const PILED_UP: u64 = 90;

impl Builder {
    /// One round for the buildings handed over. Call it every tick; it acts twice a second.
    pub fn act_for_a_person(&mut self, g: &mut Game, intel: &Intel, buildings: &BTreeSet<u32>) {
        if !(g.world.tick + self.turn as u64 * 7).is_multiple_of(12) {
            return;
        }
        let p = self.player;
        let wk = self.plan.worker;
        let changed = self.only.as_ref() != Some(buildings);
        if changed {
            self.only = Some(buildings.clone());
        }
        self.reserve = Cost::default();
        self.v4.energy_wanted = false;
        let tick = g.world.tick;
        self.v4.gathered.push_back((tick, g.player(p).gathered_matter_milli));
        while self.v4.gathered.front().is_some_and(|s| s.0 + 20 * (TICKS_PER_SECOND as u64) < tick) {
            self.v4.gathered.pop_front();
        }
        // The army, chosen again every ten seconds, and when a building's handed over or
        // taken back.
        if changed || (tick / 12).is_multiple_of(20) || self.composer.as_ref().is_some_and(|c| c.at_work()) {
            self.recompose(g, intel);
        }

        self.supply4(g, intel);
        self.detector_for_a_person(g, intel);

        let workers = self.workers(g);
        let want = self.workers_for_a_person(g);
        let halls: Vec<u32> = self.halls(g).into_iter().filter(|&b| self.runs(b)).collect();
        let fighter = |u: usize| u != wk && g.units[u].gather.is_empty() && crate::intel::fights(g, u);
        let army: u32 = (0..g.units.len()).filter(|&u| fighter(u)).map(|u| g.count_units(p, u) as u32 * crate::planner::worth(g, u)).sum();
        let kind_of = |b: u32| g.building(b).map(|bd| &g.building_kinds[bd.kind]);
        let makes_fighters = halls.iter().filter_map(|&b| kind_of(b)).any(|k| k.trains.iter().any(|&u| fighter(u) && self.makeable(g, u)));
        let one_place = halls.iter().filter_map(|&b| kind_of(b)).all(|k| k.slots <= 1);
        let theirs: u32 = intel.roster().map(|r| crate::planner::worth(g, r.kind)).sum();
        let mine: i64 = g.world.units.iter().filter(|u| u.owner == p && fighter(u.kind)).map(|u| intel.unit_power(g, u.id)).sum();
        // (An enemy at the door that's more than a nuisance: fighters before anything.)
        let attacked = intel.threat.is_some_and(|(_, power)| power * 4 > mine);
        let level = workers.saturating_sub(FIRST_WORKERS) as u32 * total(g.units[wk].cost);
        let fighters_first = attacked || (makes_fighters && one_place && (army < level || (army < theirs && workers * 3 >= FIRST_WORKERS * 2)));

        if fighters_first {
            self.train_army(g, false, wk);
            // (Workers out of what's over once the dearest of the army's units is paid for.)
            let dearest = self.plan.army.iter().filter(|a| self.makeable(g, a.0)).map(|a| g.units[a.0].cost.matter).max().unwrap_or(0);
            self.set_aside(Cost { matter: dearest, energy: 0 });
            if !halls.is_empty() {
                self.workers4(g, workers, want, false, true);
            }
            return;
        }
        if !halls.is_empty() {
            // (Every place at once in one that has nothing else to make, and while there's a
            // first base still to fill.)
            if self.v4.first_base == 0 {
                self.v4.first_base = self.rooms(g, Resource::Matter).max(8);
            }
            let fast = !one_place && (!makes_fighters || workers < self.v4.first_base);
            self.workers4(g, workers, want, fast, false);
        }
        self.research(g, Some(SAVE_AT));
        self.change_units(g, intel);
        self.train_army(g, workers < want, wk);
    }

    /// The units these buildings can make as things stand, and what those turn into once
    /// what that needs is up.
    pub(in crate::build) fn within_reach(&self, g: &Game) -> BTreeSet<usize> {
        let p = self.player;
        let done = |kind: usize| g.buildings.iter().any(|b| b.owner == p && b.complete && g.building_kinds[b.kind].counts_as.contains(&kind));
        let made: BTreeSet<usize> = (0..g.units.len()).filter(|&u| self.makeable(g, u)).collect();
        (0..g.units.len())
            .filter(|&u| match crate::planner::made_from(g, u) {
                Some(from) => made.contains(&from) && g.units[u].requires.iter().all(|&r| done(r)),
                None => made.contains(&u),
            })
            .collect()
    }

    /// Takes up the army chosen for a person's buildings: with none chosen (nothing's been
    /// seen of the enemy yet, or it's still being worked out) what it had, unless that's
    /// nothing they can make, and then what looks best by the numbers alone. (That's no army
    /// at all where they only make workers, or only research.)
    pub(in crate::build) fn take_up(&mut self, g: &Game, chosen: Option<Vec<(usize, u32)>>) {
        if let Some(army) = chosen {
            (self.plan.army, self.plan.changes) = crate::planner::split_changes(g, army);
        }
        if !self.plan.army.iter().any(|a| self.makeable(g, a.0)) {
            let army = self.composer.as_ref().map_or(Vec::new(), |c| c.by_numbers(g, &self.within_reach(g)));
            (self.plan.army, self.plan.changes) = crate::planner::split_changes(g, army);
        }
    }

    /// What a building handed over makes, the best by the numbers first, where none of it is
    /// in the plan or has been weighed against the enemy's army: nothing's been seen of that
    /// yet, or nothing since the building was handed over. (Empty otherwise, and while it's
    /// being weighed.)
    pub(in crate::build) fn unranked_here(&self, g: &Game, building: u32) -> Vec<usize> {
        let Some(c) = self.composer.as_ref().filter(|c| !c.pending) else { return Vec::new() };
        let Some(b) = g.building(building) else { return Vec::new() };
        let here: BTreeSet<usize> = g.building_kinds[b.kind].trains.iter().copied().filter(|&u| u != self.plan.worker && self.makeable(g, u)).collect();
        if self.plan.army.iter().map(|a| a.0).chain(c.ranked.iter().map(|r| r.0)).any(|u| here.contains(&u)) {
            return Vec::new();
        }
        let mut army = c.by_numbers(g, &here);
        army.sort_by_key(|a| (std::cmp::Reverse(a.1), a.0));
        army.into_iter().map(|a| a.0).collect()
    }

    /// The share of what's spent on the army that's energy: what's to be made here counted by
    /// its shares, for as many buildings as were handed over, and with it whatever the person
    /// could be making in the ones that weren't, each alike.
    fn energy_share_for_a_person(&self, g: &Game) -> f64 {
        let p = self.player;
        let fighter = |u: usize| u != self.plan.worker && g.units[u].gather.is_empty();
        let done = |kind: usize| g.buildings.iter().any(|b| b.owner == p && b.complete && g.building_kinds[b.kind].counts_as.contains(&kind));
        let mut here = 0;
        let (mut m, mut e, mut others) = (0.0, 0.0, 0.0);
        for b in g.buildings.iter().filter(|b| b.owner == p && b.complete) {
            let can: Vec<Cost> = g.building_kinds[b.kind].trains.iter().filter(|&&u| fighter(u) && g.units[u].requires.iter().all(|&r| done(r))).map(|&u| g.units[u].cost).collect();
            if can.is_empty() {
                continue;
            }
            if self.runs(b.id) {
                here += 1;
                continue;
            }
            let all: f64 = can.iter().map(|&c| total(c) as f64).sum::<f64>().max(1.0);
            m += can.iter().map(|c| c.matter as f64).sum::<f64>() / all;
            e += can.iter().map(|c| c.energy as f64).sum::<f64>() / all;
            others += 1.0;
        }
        let share = self.energy_share(g);
        (m, e) = (m + here as f64 * (1.0 - share), e + here as f64 * share);
        if here as f64 + others == 0.0 || m + e <= 0.0 { 0.0 } else { e / (m + e) }
    }

    /// The army that research is chosen to improve: a bot's plan. For a person's buildings
    /// it's every fighter there is, however it was made, with what's to be made next: what's
    /// handed over may be nothing but the place it's researched.
    pub(in crate::build) fn to_improve(&self, g: &Game) -> Vec<(usize, u32)> {
        if self.only.is_none() {
            return self.plan.army.clone();
        }
        let mut army: BTreeMap<usize, u32> = self.plan.army.iter().copied().collect();
        for (_, into, share) in &self.plan.changes {
            *army.entry(*into).or_default() += share;
        }
        for u in g.world.units.iter().filter(|u| u.owner == self.player && g.units[u.kind].gather.is_empty()) {
            *army.entry(u.kind).or_default() += g.units[u.kind].supply2;
        }
        army.into_iter().collect()
    }

    /// The supply of every fighter there is or being made, however it was made.
    pub(in crate::build) fn all_fighters(&self, g: &Game) -> u32 {
        (0..g.units.len()).filter(|&u| g.units[u].gather.is_empty() && crate::intel::fights(g, u)).map(|u| g.count_units(self.player, u) as u32 * g.units[u].supply2).sum()
    }

    /// One unit that detects, once the enemy's shown something invisible or everything it
    /// takes to make it, and there's none alive.
    fn detector_for_a_person(&mut self, g: &mut Game, intel: &Intel) {
        if !(intel.seen_invisible || intel.hiders_possible) {
            return;
        }
        let p = self.player;
        let detects = |u: usize| u != self.plan.worker && g.units[u].gather.is_empty() && g.combat_kinds[u].detects() && g.world.kinds[u].mask != 0;
        if (0..g.units.len()).any(|u| detects(u) && g.count_units(p, u) > 0) {
            return;
        }
        let Some(d) = (0..g.units.len()).filter(|&u| detects(u) && self.makeable(g, u)).min_by_key(|&u| (total(g.units[u].cost), u)) else { return };
        let Some(b) = g.buildings.iter().filter(|b| b.owner == p && b.complete && self.runs(b.id) && g.building_kinds[b.kind].trains.contains(&d)).min_by_key(|b| (b.queue.len() + b.active.len(), intel.frame.key(g.building_center(b)))).map(|b| b.id) else { return };
        let cost = g.units[d].cost;
        if g.spendable(p).1 < cost.energy as u64 {
            self.v4.energy_wanted = true;
        } else if !self.afford(g, cost) {
            self.set_aside(cost);
        } else {
            let _ = g.queue_train(b, d, None);
        }
    }

    /// How many workers a person's bases can use: on the matter in reach, on as much energy as
    /// their units call for, and as many again as are away building or scouting.
    fn workers_for_a_person(&self, g: &Game) -> usize {
        let on_energy = (self.energy_share_for_a_person(g) * self.workers(g) as f64 * 1.15).ceil() as usize;
        (self.rooms_soon(g) + on_energy.max(2).min(self.rooms(g, Resource::Energy)) + self.workers_away(g)).min(self.plan.max_workers)
    }

    /// What a worker made for a person gathers: energy while the units they can make call for
    /// more workers on it than there are, unless it's piling up; and energy too where it's
    /// matter that's piling up.
    pub(super) fn job_for_a_person(&self, g: &Game) -> Resource {
        let p = self.player;
        let on = g.jobs.iter().filter(|(id, r)| **r == Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == p)).count();
        if on >= self.rooms(g, Resource::Energy) {
            return Resource::Matter;
        }
        let faction = g.player(p).faction;
        let (matter, energy) = g.spendable(p);
        // (The dearest thing the side might buy: a person has some by for that.)
        let prices = (0..g.building_kinds.len()).filter(|&b| g.building_kinds[b].faction == faction).map(|b| g.building_kinds[b].cost).chain((0..g.units.len()).filter(|&u| g.units[u].faction == faction).map(|u| g.units[u].cost));
        let dearest = prices.fold(Cost::default(), |d, c| Cost { matter: d.matter.max(c.matter), energy: d.energy.max(c.energy) });
        let soon = (self.v4.income() * PILED_UP * TICKS_PER_SECOND as u64 / 1000) as f64;
        let share = self.energy_share_for_a_person(g).min(0.9);
        if energy as f64 > soon * share / (1.0 - share) + dearest.energy as f64 {
            return Resource::Matter;
        }
        let short = on < (share * self.workers(g) as f64 * 1.15).ceil() as usize;
        // (Two to begin with: once there are workers enough, or at once for a unit that detects.)
        let a_start = on < 2 && (self.v4.energy_wanted || energy < dearest.energy as u64 && self.workers(g) >= FIRST_WORKERS);
        let matter_piled = energy < dearest.energy as u64 && matter as f64 > soon + dearest.matter as f64;
        if short || a_start || matter_piled { Resource::Energy } else { Resource::Matter }
    }
}
