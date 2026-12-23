//! The army chosen by mixes of units (`mixes`), for bot v5: what the build layer tells the
//! chooser of how things stand, and what it does with the answer. (`recompose` is the way it's
//! chosen one unit at a time.)

use super::*;
use crate::planner::{Composition, Wanted};
use std::collections::BTreeSet;

/// How many seconds ahead the army's chosen for: what's gathered in that time is what there is
/// to spend on it, and what a building costs is weighed against that. (A guess, as the next is:
/// neither has been tried another way.)
const AHEAD: u32 = 150;
/// The part of what's gathered that goes on the army and what makes it, with the rest on
/// workers, main buildings and supply.
const FOR_THE_ARMY: f64 = 0.6;

impl Builder {
    /// Has the army chosen by mixes of units from here on.
    pub fn choose_by_mixes(&mut self, g: &Game) {
        if self.composer.is_some() {
            self.composer = Some(crate::planner::Composer::by_mixes(g, self.player));
            // (How many healers and casters there are to be is the chooser's to say.)
            self.plan.support.clear();
        }
    }

    /// What there is to spend on the army in the time ahead, by what's in the bank and what's
    /// come in lately.
    fn to_spend(&self, g: &Game) -> f64 {
        let pl = g.player(self.player);
        let bank = pl.matter() as f64 + pl.energy() as f64;
        // (That's matter. Energy comes with it as it has so far.)
        let with_energy = 1.0 + pl.gathered_energy_milli as f64 / pl.gathered_matter_milli.max(1) as f64;
        bank + self.income_per_second() as f64 * with_energy * AHEAD as f64 * FOR_THE_ARMY
    }

    /// One round of choosing the army: twice a second, as fights are tried in the background.
    pub(in crate::build) fn recompose_by_mixes(&mut self, g: &Game, intel: &Intel) {
        let p = self.player;
        let mut places = vec![0.0; g.building_kinds.len()];
        for b in g.buildings.iter().filter(|b| b.owner == p) {
            places[b.kind] += 1.0;
        }
        for t in &self.todo {
            places[t.0] += 1.0;
        }
        for (id, t) in &g.tasks {
            if let Task::Build { kind, .. } = t
                && g.world.unit(*id).is_some_and(|u| u.owner == p)
            {
                places[*kind] += 1.0;
            }
        }
        let built: BTreeSet<usize> = (0..places.len()).filter(|&k| places[k] > 0.0).collect();
        let short = self.supply_short(g);
        let among = self.only.is_some().then(|| self.within_reach(g));
        let mut have: Vec<(usize, f64)> = Vec::new();
        for k in (0..g.units.len()).filter(|&k| g.units[k].gather.is_empty()) {
            let n = g.count_units(p, k) + self.making(g, k);
            if n > 0 {
                have.push((k, (n as u32 * crate::planner::worth(g, k)) as f64));
            }
        }
        let mut seen: BTreeMap<usize, i64> = BTreeMap::new();
        for r in intel.roster() {
            *seen.entry(r.kind).or_default() += crate::planner::worth(g, r.kind) as i64;
        }
        let mut seen: Vec<(usize, i64)> = seen.into_iter().collect();
        seen.sort_by_key(|&(k, w)| (std::cmp::Reverse(w), k));
        // (With nobody to tell it what the enemy's army is reckoned to be, as for a person's
        // buildings, it's taken to be as much as this side's.)
        let unseen = seen.is_empty();
        let mine: f64 = have.iter().map(|h| h.1).sum();
        let foe_worth = mine.max(self.v4.reckoned as f64).max(seen.iter().map(|s| s.1 as f64).sum());
        let wanted = Wanted { seen, foe_worth, have, spend: self.to_spend(g), ticks: AHEAD * TICKS_PER_SECOND as u32, places, by_supply: short };
        let Some(composer) = self.composer.as_mut() else { return };
        composer.among = among;
        let chosen = composer.compose_mixes(g, &wanted, &built);
        if self.only.is_some() {
            self.take_up(g, chosen.map(|c| c.army));
            return;
        }
        // (Taken up every ten seconds, as what's thought best may yet be put right by the next
        // few fights, and each kind in it may call for a building.)
        if !(g.world.tick / 12).is_multiple_of(20) {
            return;
        }
        let Some(Composition { army, tech }) = chosen else { return };
        // (Before anything of the enemy's has been seen, when to build is for the rest of the
        // build layer to say, `projects4`: called for here, the first building for the army was
        // on the list at fifteen seconds, ahead of the second base.)
        let tech = if unseen { Vec::new() } else { tech };
        self.take_up_army(g, intel, army, tech, &built);
    }
}
