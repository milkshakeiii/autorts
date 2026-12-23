//! Bot v5's scouts (level 5): so far those of level 2 and up (`Tactics::watch`), kept in the
//! table of who does what.

use super::*;

/// What the scouts' part keeps to itself.
#[derive(Clone, Debug, Default)]
pub(super) struct Lookout {}

impl Tactics {
    /// The scouts, once a second, before anybody else is given a job.
    pub(super) fn run_scouts(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        self.watch(g, intel, tick);
        let out: Vec<u32> = self.scouts.keys().copied().collect();
        self.keep_on(g, intel, Job::Scout, &out);
    }
}
