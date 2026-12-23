//! Bot v5's raids (level 5): so far the one raid of level 3 and up (`Tactics::run_raid`), its
//! raiders kept in the table of who does what.

use super::*;

/// What the raids keep to themselves.
#[derive(Clone, Debug, Default)]
pub(super) struct Raids {}

/// (There's only one at a time yet.)
const THE_RAID: Job = Job::Raid(0);

impl Tactics {
    /// The raids, once a second: after the scouts are chosen, and before the guards.
    pub(super) fn run_raids(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        // (Whoever's been given another job is off it: the player can make a scout of anyone.)
        if let Some(r) = self.raid.as_mut() {
            r.units.retain(|id| self.jobs.of(*id) == Some(THE_RAID));
        }
        self.run_raid(g, intel, tick);
        let out: Vec<u32> = self.raid.iter().flat_map(|r| r.units.iter().copied()).filter(|id| g.world.unit(*id).is_some()).collect();
        self.keep_on(g, intel, THE_RAID, &out);
    }

    /// The raid a unit is on, for the small decisions: whether it's on its way back, and
    /// where the workers are that it's after.
    pub(super) fn raid_of5(&self, id: u32) -> Option<(bool, Pos)> {
        let Some(Job::Raid(_)) = self.jobs.of(id) else { return None };
        self.raid.as_ref().map(|r| (r.home, r.target))
    }
}
