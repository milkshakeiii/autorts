//! Automated buildings: the player hands a building over to the bot, which then
//! chooses what it makes, as it does for a side of its own (Henry's wishlist, after
//! the first playtest).
//!
//! It is the bot's own build layer that runs them, limited to what's been handed
//! over: `build::economy::handed` says how. It spends only what isn't promised to
//! buildings the player has ordered, and it builds nothing: supply buildings,
//! production and tech stay the player's to place.

use std::collections::BTreeSet;

use autorts_sim::game::Game;

use crate::build::Builder;
use crate::intel::Intel;
use crate::planner::plan;

#[cfg(test)]
mod tests;

#[derive(Clone)]
pub struct Automation {
    player: u8,
    /// The buildings handed over.
    pub buildings: BTreeSet<u32>,
    /// The bot's build layer, which runs them.
    builder: Builder,
}

impl Automation {
    /// For a side that thinks on that player's ticks (`Bot::think_on`).
    pub fn new(g: &Game, player: u8, turn: u8) -> Automation {
        // (It draws nothing by chance, so its seed's no matter.)
        let mut builder = Builder::new(g, player, plan(g, g.player(player).faction), 1);
        builder.turn = turn;
        Automation { player, buildings: BTreeSet::new(), builder }
    }

    /// What it's about, in a line, for logs.
    pub fn says(&self, g: &Game) -> String {
        format!("automated {}: {}", self.buildings.len(), self.builder.describe_state(g))
    }

    /// The army it makes now: unit kinds and their shares.
    pub fn army(&self) -> &[(usize, u32)] {
        &self.builder.plan.army
    }

    /// Which of the player's units are out on something (scouting, say): they're left to it.
    pub(crate) fn on_jobs(&mut self, ids: BTreeSet<u32>) {
        self.builder.on_jobs = ids;
    }

    /// Twice a second: fills the automated buildings' free slots.
    pub fn act(&mut self, g: &mut Game, intel: &Intel) {
        self.buildings.retain(|&b| g.building(b).is_some_and(|bd| bd.owner == self.player));
        if !self.buildings.is_empty() {
            self.builder.act_for_a_person(g, intel, &self.buildings);
        }
    }
}

/// Whether a building has anything to automate: units it makes, or research.
pub fn can_automate(g: &Game, building: u32) -> bool {
    g.building(building).is_some_and(|b| {
        let k = &g.building_kinds[b.kind];
        !k.trains.is_empty() || !k.research.is_empty()
    })
}
