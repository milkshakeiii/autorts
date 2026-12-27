//! The bot. A bot for one player is made of layers:
//!
//! - `intel`: what the player can see and remembers. Every layer works from this,
//!   never from what's hidden by fog of war.
//! - `tactics`: runs the units. It's the same for every side, and it's what runs a
//!   human player's units too.
//! - `planner`: works out what the side can make, and what it needs for it, from the
//!   faction's data, and chooses its army to suit the enemy's.
//! - `build`: runs the economy and makes that army. A human player takes these two
//!   layers' place, but for the buildings they hand over (`automate`).
//! - `fight`: tries a fight out on a practice field, with the real rules, before
//!   it's taken.
//!
//! **There is one bot, `v5`** (design/bots.md). It's the opponent in every mode of the
//! game. What else goes by a name here is that bot in part, or a script:
//! - `tactics5`: its tactical layer alone, for a human player's units: everything the
//!   bot's own units do, scouting included. (Henry, 2026-12-12: "the player should
//!   always get the best unit micro, including scouting and harassing and so forth".)
//! - `v5x`: the bot with whatever's being tried out switched on, for working on it.
//! - `person5`: for tests, a stand-in for a person's side: the tactical layer, with
//!   someone who only presses buttons doing the building (`person`).
//! - `rush`: a script that rushes (`build::rush`): one level of the campaign, and what
//!   the bot is tried against to see that a rush is possible and not the best there is.
//! - `idle`: does nothing: an enemy that a campaign level's own script moves, and tests.
//!
//! The bots before it, `v0` to `v4` with their own tactical layers and "reference bot
//! 0", were taken out in December 2026: they're in the history, up to commit b7db9ef.
//! Notes here that measure something against "bot v4" are from when it was there.

pub mod automate;
pub mod build;
pub mod campaign;
pub mod duel;
pub mod fight;
pub mod frame;
pub mod intel;
pub mod matches;
pub mod mirror;
pub mod person;
pub mod planner;
pub mod replay;
pub mod tactics;
pub mod trace;
#[cfg(test)]
mod tests;

use autorts_sim::game::Game;
use autorts_sim::rng::Rng;
use autorts_sim::world::TICKS_PER_SECOND;

use build::Builder;
use build::rush::Rush;
use intel::Intel;
use tactics::Tactics;

/// Every name a match takes: the bot, its tactical layer by itself, and the scripts.
pub const BOTS: [&str; 5] = ["v5", "tactics5", "person5", "rush", "idle"];

#[derive(Clone)]
pub struct Bot {
    pub player: u8,
    /// Which of the two players' ticks it thinks on: see `think_on`.
    turn: u8,
    pub name: String,
    pub intel: Intel,
    builder: Option<Builder>,
    pub tactics: Option<Tactics>,
    /// The script that rushes, in place of both.
    rush: Option<Rush>,
    /// The buildings a person has handed over to the bot, if any.
    pub automation: Option<automate::Automation>,
    /// Who does the building, for a stand-in for a person's side.
    person: Option<person::Person>,
}

impl Bot {
    /// A bot by name, for a player of a match that's just been set up.
    pub fn new(name: &str, g: &Game, player: u8, seed: u64) -> Result<Bot, String> {
        let intel = Intel::new(g, player);
        let faction = g.player(player).faction;
        let mut rng = Rng::new(seed ^ (player as u64) << 32 ^ 0xb07);
        let mut bot = Bot { player, turn: player, name: name.to_string(), intel, builder: None, tactics: None, rush: None, automation: None, person: None };
        match name {
            // (Bot v5x is bot v5 with whatever's being tried out switched on, `alt` in its two
            // layers: for working on the bot. A change is tried against the bot without it, in
            // the league, and kept only if it wins there. With nothing being tried, the two are
            // the same.)
            "v5" | "v5x" => {
                bot.tactics = Some(Tactics::new(g, &bot.intel, rng.next_u64()));
                bot.builder = Some(Builder::new(g, player, planner::plan(g, faction), rng.next_u64()));
                bot.try_out(name == "v5x");
            }
            "tactics5" | "person5" => {
                let mut tactics = Tactics::new(g, &bot.intel, rng.next_u64());
                // There's no build layer here to tell anything.
                tactics.advises = false;
                bot.tactics = Some(tactics);
                if name == "person5" {
                    let sites = Builder::new(g, player, planner::plan(g, faction), rng.next_u64());
                    bot.person = Some(person::Person::new(g, player, sites));
                }
            }
            "rush" => bot.rush = Some(Rush::new(g, player, rng.next_u64())),
            "idle" => {}
            other => return Err(format!("no bot called {other}: there's {} (a match saved by an older version plays in that version)", BOTS.join(", "))),
        }
        Ok(bot)
    }

    /// Switches on or off whatever's being tried out: see `new`.
    pub fn try_out(&mut self, on: bool) {
        if let Some(t) = &mut self.tactics {
            t.alt = on;
        }
        if let Some(b) = &mut self.builder {
            b.alt = on;
        }
    }

    /// Has this bot think on a player's ticks: 1 or 2. A match's two bots
    /// think on different ticks, so that a tick hasn't the thinking of both to
    /// wait for: what each knows is brought up to date and its army's
    /// decisions made three ticks apart, and what to build is decided five
    /// apart, the bot with player 2's ticks first. Left to itself a bot has
    /// its own player's.
    ///
    /// It matters who has which. The first has its first worker begun a fifth
    /// of a second sooner, and stays that much ahead. And a bot looks every
    /// four seconds at whether it could hold its base: where the answer
    /// changes between one bot's look and the other's, three ticks on, the
    /// one that looked too soon acts on it four seconds late. So a match
    /// draws it (`Setup::start`).
    pub fn think_on(&mut self, turn: u8) {
        self.turn = turn;
        if let Some(b) = self.builder.as_mut() {
            b.turn = turn;
        }
        if let Some(t) = self.tactics.as_mut() {
            t.turn = turn;
        }
        if let Some(r) = self.rush.as_mut() {
            r.think_on(turn);
        }
    }

    /// The player whose ticks it thinks on.
    pub fn turn(&self) -> u8 {
        self.turn
    }

    /// Hands buildings over to the bot to choose what they make, or takes them
    /// back.
    pub fn automate(&mut self, g: &Game, buildings: &[u32], on: bool) {
        let me = self.player;
        let turn = self.turn;
        let a = self.automation.get_or_insert_with(|| automate::Automation::new(g, me, turn));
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

    /// What its build layer is about, in a line, for logs.
    pub fn plan_says(&self, g: &Game) -> String {
        match (&self.builder, &self.automation) {
            (Some(b), _) => b.describe_state(g),
            (_, Some(a)) => a.says(g),
            _ => String::new(),
        }
    }

    /// What its build layer is going by now, for tools that ask how good its choices are: the
    /// army, and what of it turns into something else.
    pub fn build_plan(&self) -> Option<&build::Plan> {
        self.builder.as_ref().map(|b| &b.plan)
    }

    /// The army this bot is making now: unit kinds and their shares.
    pub fn army_plan(&self) -> Vec<(usize, u32)> {
        match (&self.builder, &self.automation) {
            (Some(b), _) => b.plan.army.clone(),
            (_, Some(a)) => a.army().to_vec(),
            _ => Vec::new(),
        }
    }

    /// One tick: call it before the game's own step.
    pub fn act(&mut self, g: &mut Game) {
        let tick = g.world.tick;
        if (tick + self.turn as u64 * 3).is_multiple_of(TICKS_PER_SECOND as u64) && self.name != "idle" {
            self.intel.update(g);
            trace::say(|| format!("player {} knows: {}", self.player, self.intel.says()));
        }
        if let Some(b) = self.builder.as_mut() {
            // (Buildings that shoot are only for an enemy that's all in: they can't go
            // anywhere, and against one that grows the money's worth more as army. Up to 16 went
            // up, before anything else. Without them it won 38 and lost 9 of 48 against itself with
            // Skyfleet, 36 to 27 with Zerg and 28 to 19 with the Swarm, and as many against the
            // rush, 2026-12-24.)
            b.towers_wanted = self.tactics.as_ref().is_some_and(|t| t.towers_wanted && t.all_in);
            // (The two layers settle between them how big an army is wanted:
            // see `Tactics::safety`.)
            if let Some(t) = self.tactics.as_mut() {
                b.set_safety(t.exposed, t.incoming, t.reckoned, t.army_threat().is_some());
                if tick.is_multiple_of(TICKS_PER_SECOND as u64) {
                    t.potential = b.potential(g, 20 * TICKS_PER_SECOND);
                    t.remake = b.remake(g);
                }
                b.on_jobs = t.on_a_job();
            }
            trace::say(|| format!("player {}'s builder: {}", b.player, b.says(g)));
            b.act(g, &self.intel);
        }
        if let Some(mut who) = self.person.take() {
            let hand = who.act(g, &self.intel, |b| self.automated(b));
            self.automate(g, &hand, true);
            self.person = Some(who);
        }
        if let Some(a) = self.automation.as_mut() {
            trace::say(|| format!("player {}'s automated buildings: {}", self.player, a.says(g)));
            if let Some(t) = &self.tactics {
                a.on_jobs(t.on_a_job());
            }
            a.act(g, &self.intel);
        }
        if let Some(t) = self.tactics.as_mut() {
            t.act(g, &mut self.intel);
        }
        if let Some(r) = self.rush.as_mut() {
            r.act(g, &mut self.intel);
        }
    }
}
