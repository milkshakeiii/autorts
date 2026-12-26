//! Playing a whole match between two bots, without graphics.
//!
//! A match is fixed by its setup: the factions, the bots, a seed and the map.
//! Playing the same setup again gives the same match, so a setup is also a
//! replay.

use autorts_sim::data::Faction;
use autorts_sim::test_factions::TestFaction;
use autorts_sim::game::{Game, MAPS};
use autorts_sim::rng::Rng;
use autorts_sim::world::TICKS_PER_SECOND;

use crate::Bot;

/// Who a player plays as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Team {
    /// **For testing only**: Terran or Zerg (`autorts_sim::test_factions`).
    Test(TestFaction),
    /// A team of somebody's own, as a faction file: a drafted deck's, one made on the
    /// army-building screen, or one of `data/teams`.
    Own(String),
}

impl Team {
    /// What a setup line calls it. A team of its own is only `own` there: a replay saves its
    /// file on lines of its own.
    pub fn name(&self) -> &'static str {
        match self {
            Team::Test(f) => f.name(),
            Team::Own(_) => "own",
        }
    }

    pub fn load(&self) -> Result<Faction, String> {
        match self {
            Team::Test(f) => Ok(f.load()),
            Team::Own(text) if text.is_empty() => Err("the team's file is missing".into()),
            Team::Own(text) => Faction::parse(text).map_err(|e| e.to_string()),
        }
    }
}

/// Everything that decides a match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    /// Each player's team. Player 1 starts top left.
    pub teams: [Team; 2],
    pub bots: [String; 2],
    pub seed: u64,
    /// A match still going after this many game minutes is stopped and counted
    /// as stalled.
    pub max_minutes: u32,
    /// The map it's played on.
    pub map: MapChoice,
}

/// The map a match is played on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapChoice {
    /// One built into the program (`autorts_sim::game::MAPS`), by its name.
    Named(String),
    /// A map of the match's own: a map file's text, and its resources file's.
    /// A setup line says only `map=own`; a replay saves the two on lines of
    /// their own, as it does a player's own team.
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
            MapChoice::Own { .. } => "own",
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

impl Setup {
    /// One line of text, to save a match as a replay.
    /// A team of its own isn't in it, only that it is one: a replay saves its file besides.
    pub fn to_line(&self) -> String {
        let mut line = format!("teams={},{} bots={},{} seed={} minutes={}", self.teams[0].name(), self.teams[1].name(), self.bots[0], self.bots[1], self.seed, self.max_minutes);
        // (The first built-in map goes unsaid, as it did when it was the only one.)
        if self.map != MapChoice::default() {
            line += &format!(" map={}", self.map.name());
        }
        line
    }

    pub fn new(teams: [Team; 2], bots: [&str; 2], seed: u64, max_minutes: u32) -> Setup {
        Setup { teams, bots: bots.map(str::to_string), seed, max_minutes, map: MapChoice::default() }
    }

    /// For testing: a match between the test factions.
    pub fn test(factions: [TestFaction; 2], bots: [&str; 2], seed: u64, max_minutes: u32) -> Setup {
        Setup::new(factions.map(Team::Test), bots, seed, max_minutes)
    }

    /// A match between two teams of their own, by their files.
    pub fn own(teams: [String; 2], bots: [&str; 2], seed: u64, max_minutes: u32) -> Setup {
        Setup::new(teams.map(Team::Own), bots, seed, max_minutes)
    }

    pub fn from_line(line: &str) -> Result<Setup, String> {
        let mut s = Setup::test([TestFaction::Terran, TestFaction::Zerg], ["v5", "v5"], 0, 40);
        for part in line.split_whitespace() {
            let (key, value) = part.split_once('=').ok_or_else(|| format!("{part}: expected key=value"))?;
            let pair = || value.split_once(',').ok_or_else(|| format!("{key} needs two values with a comma"));
            match key {
                // (What setup lines said when the older bots were there to play them.)
                "factions" => return Err("this is a match from before 2026-12-26: it plays only in the game of its time".into()),
                "teams" => {
                    let (a, b) = pair()?;
                    // A team of its own is filled in by the replay's team lines.
                    let team = |n: &str| match n {
                        "own" => Ok(Team::Own(String::new())),
                        _ => TestFaction::from_name(n).map(Team::Test).ok_or_else(|| format!("no team called {n}: there are terran and zerg, the test factions")),
                    };
                    s.teams = [team(a)?, team(b)?];
                }
                "bots" => {
                    let (a, b) = pair()?;
                    s.bots = [a.to_string(), b.to_string()];
                }
                "seed" => s.seed = value.parse().map_err(|_| format!("seed {value} isn't a number"))?,
                "minutes" => s.max_minutes = value.parse().map_err(|_| format!("minutes {value} isn't a number"))?,
                // A map of the match's own is filled in by the replay's map lines.
                "map" if value == "own" => s.map = MapChoice::Own { text: String::new(), resources: String::new() },
                "map" if MAPS.iter().any(|m| m.0 == value) => s.map = MapChoice::Named(value.to_string()),
                "map" => return Err(format!("no map called {value}")),
                other => return Err(format!("unknown key {other}")),
            }
        }
        Ok(s)
    }

    /// The factions in the game, and each player's index into them. Only what's played is
    /// there: the test factions aren't in a match between two teams of their own.
    pub fn factions(&self) -> Result<(Vec<Faction>, [usize; 2]), String> {
        let load = |i: usize| self.teams[i].load().map_err(|e| format!("player {}'s team: {e}", i + 1));
        // (Two players of the same test faction share it. Two teams of their own don't, though
        // they may be the same: each has its own colours and pictures.)
        if matches!(self.teams[0], Team::Test(_)) && self.teams[0] == self.teams[1] {
            return Ok((vec![load(0)?], [0, 0]));
        }
        Ok((vec![load(0)?, load(1)?], [0, 1]))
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
        let bots = self.bots_for(&g)?;
        Ok((g, bots))
    }

    /// The two bots, for the game they're to play.
    pub fn bots_for(&self, g: &Game) -> Result<[Bot; 2], String> {
        let mut a = Bot::new(&self.bots[0], g, 1, self.seed)?;
        let mut b = Bot::new(&self.bots[1], g, 2, self.seed)?;
        // (Which of the two thinks first is drawn from the seed: in half of
        // all matches each has the other player's ticks. With player 2's
        // bot always first, a team of fliers against itself on Two fronts won
        // 157 matches of 254 as player 2, whichever start that was, and 125
        // of 256 with both bots on the same ticks. See `Bot::think_on`, and
        // maps/README.md, "Found while drawing them", 3n. A person's side is
        // such a bot too, in its army's decisions.)
        if Rng::new(self.seed ^ 0x7157).below(2) == 1 {
            a.think_on(2);
            b.think_on(1);
        }
        Ok([a, b])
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
