//! Playing a whole match between two bots, without graphics.
//!
//! A match is fixed by its setup: the factions, the bots, a seed and the map.
//! Playing the same setup again gives the same match, so a setup is also a
//! replay.

use autorts_sim::data::{Faction, TERRAN_TOML, ZERG_TOML};
use autorts_sim::game::{Game, MAPS};
use autorts_sim::rng::Rng;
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
    /// The map it's played on.
    pub map: MapChoice,
}

/// The map a match is played on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapChoice {
    /// One built into the program (`autorts_sim::game::MAPS`), by its name.
    Named(String),
    /// A map of the match's own: a map file's text, and its resources file's.
    /// A setup line says only `map=custom`; a replay saves the two on lines of
    /// their own, as it does a player's own faction.
    Own { text: String, resources: String },
}

impl Default for MapChoice {
    /// The demo map, which every match was played on until there were others.
    fn default() -> MapChoice {
        MapChoice::Named(MAPS[0].0.to_string())
    }
}

impl MapChoice {
    /// A map from a file, with the resources file beside it (the same name
    /// ending in `.toml`): for trying a map out before it's built in.
    pub fn from_file(path: &str) -> Result<MapChoice, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {path}: {e}"))?;
        let beside = std::path::Path::new(path).with_extension("toml");
        let resources = std::fs::read_to_string(&beside).map_err(|e| format!("can't read {}: {e}", beside.display()))?;
        Ok(MapChoice::Own { text, resources })
    }

    /// A map by what a command line says: a built-in map's name, or else a
    /// map file's path.
    pub fn from_arg(arg: &str) -> Result<MapChoice, String> {
        if MAPS.iter().any(|m| m.0 == arg) { Ok(MapChoice::Named(arg.to_string())) } else { MapChoice::from_file(arg) }
    }

    /// What a setup line calls it.
    pub fn name(&self) -> &str {
        match self {
            MapChoice::Named(name) => name,
            MapChoice::Own { .. } => "custom",
        }
    }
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
        let mut line = format!("factions={},{} bots={},{} seed={} minutes={}", name(0), name(1), self.bots[0], self.bots[1], self.seed, self.max_minutes);
        // (The first built-in map goes unsaid, as it did when it was the only one.)
        if self.map != MapChoice::default() {
            line += &format!(" map={}", self.map.name());
        }
        line
    }

    /// A match between the built-in factions (0 Terran, 1 Zerg).
    pub fn new(factions: [usize; 2], bots: [&str; 2], seed: u64, max_minutes: u32) -> Setup {
        Setup { factions, bots: bots.map(str::to_string), seed, max_minutes, custom: [None, None], map: MapChoice::default() }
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
                // A map of the match's own is filled in by the replay's map lines.
                "map" if value == "custom" => s.map = MapChoice::Own { text: String::new(), resources: String::new() },
                "map" if MAPS.iter().any(|m| m.0 == value) => s.map = MapChoice::Named(value.to_string()),
                "map" => return Err(format!("no map called {value}")),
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

    /// The game the match is played in, before anything has moved.
    pub fn game(&self) -> Result<Game, String> {
        let (list, players) = self.factions()?;
        match &self.map {
            MapChoice::Named(name) => {
                let (_, text, resources) = MAPS.iter().find(|m| m.0 == name).ok_or_else(|| format!("no map called {name}"))?;
                Game::on_map_with(text, resources, list, &players)
            }
            MapChoice::Own { text, .. } if text.is_empty() => Err("the match's own map is missing".into()),
            MapChoice::Own { text, resources } => Game::on_map_with(text, resources, list, &players),
        }
    }

    /// The match, set up and ready to step: the game and its two bots.
    pub fn start(&self) -> Result<(Game, [Bot; 2]), String> {
        let g = self.game()?;
        let mut a = Bot::new(&self.bots[0], &g, 1, self.seed)?;
        let mut b = Bot::new(&self.bots[1], &g, 2, self.seed)?;
        // (Which of two bots v4 thinks first is drawn from the seed: in half
        // of all matches each has the other player's ticks. With player 2's
        // bot always first, a team of fliers against itself on Two fronts won
        // 157 matches of 254 as player 2, whichever start that was, and 125
        // of 256 with both bots on the same ticks. See `Bot::think_on`, and
        // maps/README.md, "Found while drawing them", 3n. A person's side is
        // such a bot too, in its army's decisions. Against an older bot each
        // keeps its own player's ticks.)
        if a.level() >= 4 && b.level() >= 4 && Rng::new(self.seed ^ 0x7157).below(2) == 1 {
            a.think_on(2);
            b.think_on(1);
        }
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
