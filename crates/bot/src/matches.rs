//! Playing a whole match between two bots, without graphics.
//!
//! A match is fixed by its setup: the factions, the bots and a seed. Playing the
//! same setup again gives the same match, so a setup is also a replay.

use autorts_sim::data::{Faction, TERRAN_TOML, ZERG_TOML};
use autorts_sim::game::Game;
use autorts_sim::world::TICKS_PER_SECOND;

use crate::Bot;

/// Everything that decides a match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    /// Each player's faction: 0 Terran, 1 Zerg. Player 1 starts top left.
    pub factions: [usize; 2],
    pub bots: [String; 2],
    pub seed: u64,
    /// A match still going after this many game minutes is stopped and counted
    /// as stalled.
    pub max_minutes: u32,
    /// A player's own faction, as a faction file, in place of `factions`: one
    /// made on the army-building screen.
    pub custom: [Option<String>; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub winner: Option<u8>,
    pub ticks: u64,
    /// Stopped at the time limit with both sides still standing.
    pub stalled: bool,
    /// A fingerprint of the final state, to check that matches repeat exactly.
    pub hash: u64,
    /// Each side's units lost.
    pub lost: [u32; 2],
}

impl Outcome {
    pub fn minutes(&self) -> f64 {
        self.ticks as f64 / (60.0 * TICKS_PER_SECOND as f64)
    }
}

const FACTIONS: [&str; 2] = ["terran", "zerg"];

impl Setup {
    /// One line of text, to save a match as a replay.
    /// Their own factions aren't in it: a replay saves them on lines of their own.
    pub fn to_line(&self) -> String {
        let name = |i: usize| if self.custom[i].is_some() { "custom" } else { FACTIONS[self.factions[i]] };
        format!("factions={},{} bots={},{} seed={} minutes={}", name(0), name(1), self.bots[0], self.bots[1], self.seed, self.max_minutes)
    }

    /// A match between the built-in factions (0 Terran, 1 Zerg).
    pub fn new(factions: [usize; 2], bots: [&str; 2], seed: u64, max_minutes: u32) -> Setup {
        Setup { factions, bots: bots.map(str::to_string), seed, max_minutes, custom: [None, None] }
    }

    pub fn from_line(line: &str) -> Result<Setup, String> {
        let mut s = Setup::new([0, 1], ["v0", "v0"], 0, 40);
        let mut custom = [false, false];
        for part in line.split_whitespace() {
            let (key, value) = part.split_once('=').ok_or_else(|| format!("{part}: expected key=value"))?;
            let pair = || value.split_once(',').ok_or_else(|| format!("{key} needs two values with a comma"));
            match key {
                "factions" => {
                    let (a, b) = pair()?;
                    let f = |n: &str| if n == "custom" { Ok(0) } else { FACTIONS.iter().position(|x| *x == n).ok_or_else(|| format!("no faction called {n}")) };
                    s.factions = [f(a)?, f(b)?];
                    custom = [a == "custom", b == "custom"];
                }
                "bots" => {
                    let (a, b) = pair()?;
                    s.bots = [a.to_string(), b.to_string()];
                }
                "seed" => s.seed = value.parse().map_err(|_| format!("seed {value} isn't a number"))?,
                "minutes" => s.max_minutes = value.parse().map_err(|_| format!("minutes {value} isn't a number"))?,
                other => return Err(format!("unknown key {other}")),
            }
        }
        // Filled in by the replay's faction lines.
        for (i, c) in custom.into_iter().enumerate() {
            if c {
                s.custom[i] = Some(String::new());
            }
        }
        Ok(s)
    }

    /// The factions in the game, and each player's index into them.
    pub fn factions(&self) -> Result<(Vec<Faction>, [usize; 2]), String> {
        let mut list = vec![Faction::parse(TERRAN_TOML).expect("terran"), Faction::parse(ZERG_TOML).expect("zerg")];
        let mut players = self.factions;
        for (i, c) in self.custom.iter().enumerate() {
            if let Some(text) = c {
                let f = Faction::parse(text).map_err(|e| format!("player {}'s faction: {e}", i + 1))?;
                players[i] = list.len();
                list.push(f);
            }
        }
        Ok((list, players))
    }

    /// The match, set up and ready to step: the game and its two bots.
    pub fn start(&self) -> Result<(Game, [Bot; 2]), String> {
        let (list, players) = self.factions()?;
        let g = Game::on_demo_map_with(list, &players);
        let a = Bot::new(&self.bots[0], &g, 1, self.seed)?;
        let b = Bot::new(&self.bots[1], &g, 2, self.seed)?;
        Ok((g, [a, b]))
    }

    /// Plays the match to its end, or to the time limit.
    pub fn play(&self) -> Result<Outcome, String> {
        let (mut g, mut bots) = self.start()?;
        let limit = self.max_minutes as u64 * 60 * TICKS_PER_SECOND as u64;
        let mut winner = None;
        while g.world.tick < limit {
            step(&mut g, &mut bots);
            // Checked once a second.
            if g.world.tick.is_multiple_of(TICKS_PER_SECOND as u64) {
                winner = g.winner();
                if winner.is_some() {
                    break;
                }
            }
        }
        Ok(outcome(&g, winner))
    }
}

/// One tick of a match: both bots, then the game.
pub fn step(g: &mut Game, bots: &mut [Bot]) {
    for b in bots.iter_mut() {
        b.act(g);
    }
    g.step();
}

pub fn outcome(g: &Game, winner: Option<u8>) -> Outcome {
    let mut hash = g.world.state_hash();
    for p in &g.players {
        hash = hash.rotate_left(13) ^ p.matter_milli ^ (p.energy_milli << 20) ^ ((p.supply_used2 as u64) << 40);
    }
    for b in &g.buildings {
        hash = hash.rotate_left(7) ^ (b.hp as u64) ^ ((b.id as u64) << 32);
    }
    Outcome { winner, ticks: g.world.tick, stalled: winner.is_none(), hash, lost: [g.players[0].lost, g.players[1].lost] }
}
