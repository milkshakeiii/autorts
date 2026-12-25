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
//! - `fight`: tries a fight out on a practice field, with the real rules, before
//!   it's taken.
//!
//! The bots, by name:
//! - `v5`: the newest, for drafted teams (design/bots.md).
//! - `v4`: bot v3 with an economy that goes by its faction's own
//!   numbers and what's in the bank, not by a timetable that suits Brood
//!   War's prices (see `build::v4`), so it plays a team made on the
//!   army-building screen as well as it plays Terran. Kept exactly as it was
//!   on 2026-12-22, as the yardstick for bot v5.
//! - `v3`: bot v2 with more care for each unit in a fight: it
//!   backs away between shots from anything with less reach, shoots what its
//!   weapons hurt most, takes badly hurt units that mend fast out of the
//!   fight until they've mended, and sends a few fast units at the enemy's
//!   workers when the way is open. Its practice fights are fought this way
//!   too.
//! - `v2`: bot v1, and it keeps a scout out all match (see `tactics::Eyes`)
//!   and acts on what's seen: its first army building jumps the queue when
//!   the enemy's seen to be ahead with theirs, and with next to no army
//!   against a known one, the army comes before anything else. Kept exactly
//!   as it was, like bots v1 and v0.
//! - `v1`: its build order is worked out for its faction; it chooses its
//!   units by trying them against the enemy's whole army; and it decides
//!   whether to attack, carry on, run, or wait at home (and how many
//!   buildings that shoot it needs there) by trying the fights out first.
//!   Kept exactly as it was, like bot v0.
//! - `v0`: a build order worked out for its faction, and the tactical layer
//!   going by sums of strength. Kept exactly as it was, as the yardstick bot
//!   v1 is measured against.
//! - `ref0`: reference bot 0, deliberately simple: workers, the buildings for one
//!   unit, and everything sent at the enemy at a set time and every so often
//!   after. No tactical layer.
//! - `rush`: a handful of workers, the buildings for the opening unit, nothing
//!   but that unit, sent at the enemy every ten seconds from two minutes in.
//!   A yardstick for meeting a rush. No tactical layer.
//! - `tactics5`: bot v5's tactical layer alone, for a human player's units:
//!   everything bot v5's own units do, scouting included. (Henry, 2026-12-12:
//!   "the player should always get the best unit micro, including scouting
//!   and harassing and so forth".)
//! - `tactics4`, `tactics3`, `tactics2`, `tactics1`, `tactics`: bot v4's,
//!   v3's, v2's, v1's and v0's, which ran the player's units in earlier
//!   playtests (their replays still play). Before bot v4's they never sent a
//!   player's worker to scout.
//! - `person5`, `person4`: a stand-in for a person's side: that tactical layer,
//!   with someone who only presses buttons doing the building (`person`).
//! - `idle`: nothing.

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

use autorts_sim::combat::Order;
use autorts_sim::game::Game;
use autorts_sim::rng::Rng;
use autorts_sim::world::TICKS_PER_SECOND;

use build::Builder;
use intel::Intel;
use tactics::Tactics;

pub const BOTS: [&str; 17] = ["v5", "v4", "v3", "v2", "v1", "v0", "ref0", "rush", "person5", "person4", "tactics5", "tactics4", "tactics3", "tactics2", "tactics1", "tactics", "idle"];

/// Reference bot 0's attack: at a set time, and every so often after, every
/// fighting unit that's standing about is sent at the enemy.
struct Timed {
    next: u64,
    every: u64,
}

pub struct Bot {
    pub player: u8,
    /// Which of the two players' ticks it thinks on: see `think_on`.
    turn: u8,
    pub name: String,
    pub intel: Intel,
    builder: Option<Builder>,
    pub tactics: Option<Tactics>,
    timed: Option<Timed>,
    /// The buildings a person has handed over to the bot, if any.
    pub automation: Option<automate::Automation>,
    /// Who does the building, for a stand-in for a person's side.
    person: Option<person::Person>,
}

impl Bot {
    /// A bot by name, for a player of a match that's just been set up.
    pub fn new(name: &str, g: &Game, player: u8, seed: u64) -> Result<Bot, String> {
        fight::try_fights_at(Bot::level_of(name));
        let mut intel = Intel::new(g, player);
        intel.alike = Bot::level_of(name) >= 4;
        let faction = g.player(player).faction;
        let mut rng = Rng::new(seed ^ (player as u64) << 32 ^ 0xb07);
        let (builder, tactics, timed) = match name {
            "v0" | "v1" | "v2" | "v3" | "v4" | "v5" | "v5x" => {
                let level = match name {
                    "v0" => 0,
                    "v1" => 1,
                    "v2" => 2,
                    "v3" => 3,
                    "v4" => 4,
                    _ => 5,
                };
                // (Bot v5x is bot v5 with whatever's being tried out switched
                // on, `alt` in its two layers: for working on the bot. A change
                // is tried against the bot without it, in the league, and
                // kept only if it wins there. With nothing being tried, the
                // two are the same.)
                let alt = name == "v5x";
                let plan = if level >= 4 { planner::plan4(g, faction) } else { planner::plan(g, faction, planner::Style::Full) };
                let mut tactics = Tactics::new(g, &intel, rng.next_u64());
                tactics.scouting = true;
                tactics.set_level(level);
                tactics.alt = alt;
                // (Bot v4 asks about its fights ahead of time, so the game's
                // window can have them tried on helper threads: see
                // `Tactics::asks_ahead`. The older bots try theirs on the
                // spot, as they always did.)
                tactics.asks_ahead = level >= 4;
                let mut builder = Builder::new(g, player, plan, rng.next_u64());
                builder.alt = alt;
                if level >= 1 {
                    builder.set_level(g, level);
                    builder.set_mixed(true);
                    builder.set_asks_ahead(level >= 4);
                }
                (Some(builder), Some(tactics), None)
            }
            "ref0" => {
                let plan = planner::plan(g, faction, planner::Style::Simple);
                // The first attack at about five minutes, give or take 20 seconds.
                let at = (280 + rng.below(41)) * TICKS_PER_SECOND as u64;
                (Some(Builder::new(g, player, plan, rng.next_u64())), None, Some(Timed { next: at, every: 45 * TICKS_PER_SECOND as u64 }))
            }
            "rush" => {
                // Everything it has is sent at the enemy from two minutes in,
                // and every ten seconds after.
                let plan = planner::plan(g, faction, planner::Style::Rush);
                let at = (115 + rng.below(11)) * TICKS_PER_SECOND as u64;
                (Some(Builder::new(g, player, plan, rng.next_u64())), None, Some(Timed { next: at, every: 10 * TICKS_PER_SECOND as u64 }))
            }
            "tactics" | "tactics1" | "tactics2" | "tactics3" | "tactics4" | "tactics5" | "person4" | "person5" => {
                let mut tactics = Tactics::new(g, &intel, rng.next_u64());
                tactics.set_level(match name {
                    "tactics" => 0,
                    "tactics1" => 1,
                    "tactics2" => 2,
                    "tactics3" => 3,
                    "tactics4" | "person4" => 4,
                    _ => 5,
                });
                // There's no build layer here to tell anything.
                tactics.advises = false;
                // (From bot v4's, a player's side scouts as a bot's does.)
                tactics.scouting = Bot::level_of(name) >= 4;
                // (And asks about its fights ahead of time, as bot v4 does.)
                tactics.asks_ahead = Bot::level_of(name) >= 4;
                (None, Some(tactics), None)
            }
            "idle" => (None, None, None),
            other => return Err(format!("no bot called {other}; the bots are {}", BOTS.join(", "))),
        };
        let person = name.starts_with("person").then(|| {
            let mut sites = Builder::new(g, player, planner::plan4(g, faction), rng.next_u64());
            sites.set_level(g, Bot::level_of(name));
            person::Person::new(g, player, sites)
        });
        Ok(Bot { player, turn: player, name: name.to_string(), intel, builder, tactics, timed, automation: None, person })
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
    /// between two bots v4 draws it (`Setup::start`).
    pub fn think_on(&mut self, turn: u8) {
        self.turn = turn;
        if let Some(b) = self.builder.as_mut() {
            b.turn = turn;
        }
        if let Some(t) = self.tactics.as_mut() {
            t.turn = turn;
        }
    }

    /// The player whose ticks it thinks on.
    pub fn turn(&self) -> u8 {
        self.turn
    }

    /// Its level: 5 for bot v5 and its tactical layer by itself.
    pub fn level(&self) -> u8 {
        Bot::level_of(&self.name)
    }

    /// Hands buildings over to the bot to choose what they make, or takes them
    /// back.
    pub fn automate(&mut self, g: &Game, buildings: &[u32], on: bool) {
        let me = self.player;
        // (A side whose tactical layer asks about its fights ahead of time
        // has the trials for choosing its army asked about so too.)
        let ahead = self.tactics.as_ref().is_some_and(|t| t.asks_ahead);
        let (level, turn) = (self.level(), self.turn);
        let a = self.automation.get_or_insert_with(|| {
            let mut a = automate::Automation::new(g, me, level, turn);
            a.set_asks_ahead(ahead);
            a
        });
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
    /// army, what of it turns into something else, and the casters that go with it.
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
    /// A bot's level, by its name: 3 for bot v3 and its tactical layer.
    fn level_of(name: &str) -> u8 {
        match name {
            "v5" | "v5x" | "tactics5" | "person5" => 5,
            "v4" | "tactics4" | "person4" => 4,
            "v3" | "tactics3" => 3,
            _ => 0,
        }
    }

    pub fn act(&mut self, g: &mut Game) {
        fight::try_fights_at(Bot::level_of(&self.name));
        let tick = g.world.tick;
        if (tick + self.turn as u64 * 3).is_multiple_of(TICKS_PER_SECOND as u64) && (self.builder.is_some() || self.tactics.is_some()) {
            self.intel.update(g);
            trace::say(|| format!("player {} knows: {}", self.player, self.intel.says()));
        }
        if let Some(b) = self.builder.as_mut() {
            // (From level 5 buildings that shoot are only for an enemy that's all in: they can't go
            // anywhere, and against one that grows the money's worth more as army. Up to 16 went
            // up, before anything else. Without them it won 38 and lost 9 of 48 against itself with
            // Skyfleet, 36 to 27 with Zerg and 28 to 19 with the Swarm, and as many against the
            // rush, 2026-12-24.)
            b.towers_wanted = self.tactics.as_ref().is_some_and(|t| t.towers_wanted && (b.level < 5 || t.all_in));
            // (From level 4 the two layers settle between them how big an
            // army is wanted: see `Tactics::safety`.)
            if b.level >= 4
                && let Some(t) = self.tactics.as_mut()
            {
                b.set_safety(t.exposed, t.incoming, t.reckoned, t.army_threat(&self.intel).is_some());
                if tick.is_multiple_of(TICKS_PER_SECOND as u64) {
                    t.potential = b.potential(g, 20 * TICKS_PER_SECOND);
                    t.growth = b.income_per_second();
                    if b.level >= 5 {
                        t.remake = b.remake(g);
                    }
                }
            }
            if b.level >= 5
                && let Some(t) = &self.tactics
            {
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
