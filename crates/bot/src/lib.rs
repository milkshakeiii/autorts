//! The bot. A bot for one player is made of layers:
//!
//! - `intel`: what the player can see and remembers. Every layer works from this,
//!   never from what's hidden by fog of war.
//! - `tactics`: runs the units. It's the same for every side, and it's what runs a
//!   human player's units too.
//! - `build`: follows a build order (`plans`). A human player takes this layer's
//!   place.
//!
//! The bots, by name:
//! - `v0`: a build order for its faction, and the tactical layer.
//! - `ref0`: reference bot 0, deliberately simple: workers, one production
//!   building, and everything sent at the enemy at a set time and every so often
//!   after. No tactical layer.
//! - `tactics`: the tactical layer alone, for a human player's units.
//! - `idle`: nothing.

pub mod build;
pub mod duel;
pub mod intel;
pub mod matches;
pub mod plans;
pub mod tactics;
#[cfg(test)]
mod tests;

use autorts_sim::combat::Order;
use autorts_sim::game::Game;
use autorts_sim::rng::Rng;
use autorts_sim::world::TICKS_PER_SECOND;

use build::Builder;
use intel::Intel;
use tactics::Tactics;

pub const BOTS: [&str; 4] = ["v0", "ref0", "tactics", "idle"];

/// Reference bot 0's attack: at a set time, and every so often after, every
/// fighting unit that's standing about is sent at the enemy.
struct Timed {
    next: u64,
    every: u64,
}

pub struct Bot {
    pub player: u8,
    pub name: String,
    pub intel: Intel,
    builder: Option<Builder>,
    pub tactics: Option<Tactics>,
    timed: Option<Timed>,
}

impl Bot {
    /// A bot by name, for a player of a match that's just been set up.
    pub fn new(name: &str, g: &Game, player: u8, seed: u64) -> Result<Bot, String> {
        let intel = Intel::new(g, player);
        let terran = g.factions[g.player(player).faction].faction.name == "Terran";
        let mut rng = Rng::new(seed ^ (player as u64) << 32 ^ 0xb07);
        let (builder, tactics, timed) = match name {
            "v0" => {
                let plan = if terran { plans::terran_v0() } else { plans::zerg_v0() };
                let mut tactics = Tactics::new(g, &intel, rng.next_u64());
                tactics.scouting = true;
                (Some(Builder::new(g, player, plan, rng.next_u64())), Some(tactics), None)
            }
            "ref0" => {
                let plan = if terran { plans::terran_ref0() } else { plans::zerg_ref0() };
                // The first attack at about five minutes, give or take 20 seconds.
                let at = (280 + rng.below(41)) * TICKS_PER_SECOND as u64;
                (Some(Builder::new(g, player, plan, rng.next_u64())), None, Some(Timed { next: at, every: 45 * TICKS_PER_SECOND as u64 }))
            }
            "tactics" => (None, Some(Tactics::new(g, &intel, rng.next_u64())), None),
            "idle" => (None, None, None),
            other => return Err(format!("no bot called {other}; the bots are {}", BOTS.join(", "))),
        };
        Ok(Bot { player, name: name.to_string(), intel, builder, tactics, timed })
    }

    /// One tick: call it before the game's own step.
    pub fn act(&mut self, g: &mut Game) {
        let tick = g.world.tick;
        if (tick + self.player as u64 * 3).is_multiple_of(TICKS_PER_SECOND as u64) && (self.builder.is_some() || self.tactics.is_some()) {
            self.intel.update(g);
        }
        if let Some(b) = self.builder.as_mut() {
            b.act(g, &self.intel);
        }
        if let Some(t) = self.tactics.as_mut() {
            t.act(g, &mut self.intel);
        }
        if let Some(t) = self.timed.as_mut()
            && tick >= t.next
        {
            t.next = tick + t.every;
            let me = self.player;
            let ids: Vec<u32> = g
                .world
                .units
                .iter()
                .filter(|u| u.owner == me && !u.hidden && g.units[u.kind].gather.is_empty() && !g.combat_kinds[u.kind].attacks.is_empty())
                .filter(|u| g.fighter(u.id).is_some_and(|f| f.order == Order::Idle))
                .map(|u| u.id)
                .collect();
            if !ids.is_empty() {
                let from = g.world.unit(ids[0]).unwrap().pos;
                let to = self.intel.attack_target(g, from);
                g.order_attack_move(&ids, to);
            }
        }
    }
}
