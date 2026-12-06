//! The bot. A bot for one player is made of layers:
//!
//! - `intel`: what the player can see and remembers. Every layer works from this,
//!   never from what's hidden by fog of war.
//! - `tactics`: runs the units. It's the same for every side, and it's what runs a
//!   human player's units too.
//! - `planner`: works a build order out from the faction's data.
//! - `build`: follows that build order. A human player takes these two layers'
//!   place.
//!
//! The bots, by name:
//! - `v0`: a build order worked out for its faction, and the tactical layer.
//! - `ref0`: reference bot 0, deliberately simple: workers, the buildings for one
//!   unit, and everything sent at the enemy at a set time and every so often
//!   after. No tactical layer.
//! - `tactics`: the tactical layer alone, for a human player's units.
//! - `idle`: nothing.

pub mod automate;
pub mod build;
pub mod duel;
pub mod intel;
pub mod matches;
pub mod planner;
pub mod replay;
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
    /// The buildings a person has handed over to the bot, if any.
    pub automation: Option<automate::Automation>,
}

impl Bot {
    /// A bot by name, for a player of a match that's just been set up.
    pub fn new(name: &str, g: &Game, player: u8, seed: u64) -> Result<Bot, String> {
        let intel = Intel::new(g, player);
        let faction = g.player(player).faction;
        let mut rng = Rng::new(seed ^ (player as u64) << 32 ^ 0xb07);
        let (builder, tactics, timed) = match name {
            "v0" => {
                let plan = planner::plan(g, faction, planner::Style::Full);
                let mut tactics = Tactics::new(g, &intel, rng.next_u64());
                tactics.scouting = true;
                (Some(Builder::new(g, player, plan, rng.next_u64())), Some(tactics), None)
            }
            "ref0" => {
                let plan = planner::plan(g, faction, planner::Style::Simple);
                // The first attack at about five minutes, give or take 20 seconds.
                let at = (280 + rng.below(41)) * TICKS_PER_SECOND as u64;
                (Some(Builder::new(g, player, plan, rng.next_u64())), None, Some(Timed { next: at, every: 45 * TICKS_PER_SECOND as u64 }))
            }
            "tactics" => (None, Some(Tactics::new(g, &intel, rng.next_u64())), None),
            "idle" => (None, None, None),
            other => return Err(format!("no bot called {other}; the bots are {}", BOTS.join(", "))),
        };
        Ok(Bot { player, name: name.to_string(), intel, builder, tactics, timed, automation: None })
    }

    /// Hands buildings over to the bot to choose what they make, or takes them
    /// back.
    pub fn automate(&mut self, g: &Game, buildings: &[u32], on: bool) {
        let me = self.player;
        let a = self.automation.get_or_insert_with(|| automate::Automation::new(g, me));
        for &b in buildings {
            if on && g.building(b).is_some_and(|bd| bd.owner == me) && automate::can_automate(g, b) {
                a.buildings.insert(b);
            } else if !on {
                a.buildings.remove(&b);
            }
        }
    }

    /// Whether a building has been handed over to the bot.
    pub fn automated(&self, building: u32) -> bool {
        self.automation.as_ref().is_some_and(|a| a.buildings.contains(&building))
    }

    /// The army this bot is making now: unit kinds and their shares.
    pub fn army_plan(&self) -> Vec<(usize, u32)> {
        self.builder.as_ref().map_or(Vec::new(), |b| b.plan.army.clone())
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
        if let Some(a) = self.automation.as_mut() {
            a.act(g, &self.intel);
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
