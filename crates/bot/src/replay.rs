//! Replays of matches a person played in.
//!
//! A match between bots is fixed by its setup (see `matches`). A person's match
//! also needs what they did: every order they gave, and the tick they gave it at.
//! The game does the same thing with the same orders at the same ticks, so the
//! setup and the orders are the whole match.
//!
//! A replay is a text file:
//!
//! ```text
//! # Auto-RTS replay. ...
//! replay 1
//! build abc1234
//! started 1765000000
//! setup teams=zerg,terran bots=v5,tactics5 seed=8128 minutes=0
//! human 2
//! 1203 2 build barracks 30 40
//! 1450 2 train 17 marine
//! 1460 2 job matter 33 34 35
//! 3000 2 scout 36
//! end 11520 winner 1 hash 5f0e33a1c2d4b6e8
//! ```
//!
//! Orders are written while the match is played, so a match that's cut short
//! still leaves its replay. The last line is there only if the match ended
//! properly: won, lost, or left.
//!
//! After the setup line come a player's own team, if the setup says `own`
//! (`team 1 ...`, its file a line at a time), and the match's own map, if it
//! says `map=own` (`map ...`, its file a row at a time, then
//! `mapres ...`, its resources file).

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use autorts_sim::data::Resource;
use autorts_sim::game::{Game, Refusal, Task};

use crate::Bot;
use crate::matches::{MapChoice, Outcome, Setup, Team, outcome, step};

/// An order a person gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Put up a building of this kind with its top-left corner on this tile.
    Build { kind: usize, x: i32, y: i32 },
    /// Queue a unit at a building, gathering this resource if it gathers both.
    Train { building: u32, unit: usize, job: Option<Resource> },
    /// Queue research at a building.
    Research { building: u32, research: String },
    /// Upgrade a building into another kind.
    Upgrade { building: u32, into: usize },
    /// Turn a unit into another kind, for what that costs.
    Change { unit: u32, into: usize },
    /// Switch workers to gathering this resource.
    Job { workers: Vec<u32>, resource: Resource },
    /// Send units to scout the enemy's base.
    Scout { units: Vec<u32> },
    /// Hand buildings over to the bot to choose what they make, or take them back.
    Automate { buildings: Vec<u32>, on: bool },
}

/// Why an order wasn't carried out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Game(Refusal),
    Other(String),
}

fn resource_name(r: Resource) -> &'static str {
    match r {
        Resource::Matter => "matter",
        Resource::Energy => "energy",
    }
}

fn resource(name: &str) -> Result<Resource, String> {
    match name {
        "matter" => Ok(Resource::Matter),
        "energy" => Ok(Resource::Energy),
        other => Err(format!("no resource called {other}")),
    }
}

impl Command {
    /// Carries the order out for a player. Nothing changes if it's refused.
    pub fn apply(&self, g: &mut Game, bots: &mut [Bot], player: u8) -> Result<(), Refused> {
        match self {
            Command::Build { kind, x, y } => g.order_build(player, *kind, *x, *y).map(|_| ()).map_err(Refused::Game),
            Command::Train { building, unit, job } => {
                if g.building(*building).is_none_or(|b| b.owner != player) {
                    return Err(Refused::Game(Refusal::NotYours));
                }
                g.queue_train(*building, *unit, *job).map_err(Refused::Game)
            }
            Command::Research { building, research } => {
                if g.building(*building).is_none_or(|b| b.owner != player) {
                    return Err(Refused::Game(Refusal::NotYours));
                }
                g.queue_research(*building, research).map_err(Refused::Game)
            }
            Command::Upgrade { building, into } => {
                if g.building(*building).is_none_or(|b| b.owner != player) {
                    return Err(Refused::Game(Refusal::NotYours));
                }
                g.queue_upgrade(*building, *into).map_err(Refused::Game)
            }
            Command::Change { unit, into } => {
                if g.world.unit(*unit).is_none_or(|u| u.owner != player) {
                    return Err(Refused::Game(Refusal::NotYours));
                }
                let id = g.world.kinds[*into].id.clone();
                g.transform(*unit, &id).map_err(Refused::Game)
            }
            Command::Job { workers, resource } => {
                for &w in workers {
                    if g.world.unit(w).is_some_and(|u| u.owner == player) {
                        g.set_job(w, *resource);
                        // A worker taken off work by an order goes back to it.
                        g.tasks.entry(w).or_insert(Task::Idle);
                    }
                }
                Ok(())
            }
            Command::Automate { buildings, on } => {
                let bot = bots.iter_mut().find(|b| b.player == player).ok_or_else(|| Refused::Other("NO BOT TO HAND IT TO".into()))?;
                bot.automate(g, buildings, *on);
                Ok(())
            }
            Command::Scout { units } => {
                let bot = bots.iter_mut().find(|b| b.player == player).ok_or_else(|| Refused::Other("NO ONE TO SEND".into()))?;
                let tactics = bot.tactics.as_mut().ok_or_else(|| Refused::Other("NO ONE TO SEND".into()))?;
                let mut why = None;
                let mut sent = 0;
                for &id in units {
                    match tactics.make_scout(g, &bot.intel, id) {
                        Ok(()) => sent += 1,
                        Err(e) => why = Some(e),
                    }
                }
                match (sent, why) {
                    (0, Some(e)) => Err(Refused::Other(e.into())),
                    _ => Ok(()),
                }
            }
        }
    }

    /// The order as words, with kinds by their ids in the data.
    pub fn to_text(&self, g: &Game) -> String {
        let ids = |v: &[u32]| v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(" ");
        match self {
            Command::Build { kind, x, y } => format!("build {} {x} {y}", g.building_kinds[*kind].id),
            Command::Train { building, unit, job } => {
                let mut s = format!("train {building} {}", g.world.kinds[*unit].id);
                if let Some(r) = job {
                    s += &format!(" {}", resource_name(*r));
                }
                s
            }
            Command::Research { building, research } => format!("research {building} {research}"),
            Command::Upgrade { building, into } => format!("upgrade {building} {}", g.building_kinds[*into].id),
            Command::Change { unit, into } => format!("change {unit} {}", g.world.kinds[*into].id),
            Command::Job { workers, resource } => format!("job {} {}", resource_name(*resource), ids(workers)),
            Command::Scout { units } => format!("scout {}", ids(units)),
            Command::Automate { buildings, on } => format!("automate {} {}", if *on { "on" } else { "off" }, ids(buildings)),
        }
    }

    /// Reads an order back. `faction` is the player's, for the kinds' ids.
    pub fn from_text(g: &Game, faction: usize, s: &str) -> Result<Command, String> {
        let words: Vec<&str> = s.split_whitespace().collect();
        let num = |i: usize| -> Result<i64, String> { words.get(i).ok_or_else(|| format!("{s}: too short"))?.parse::<i64>().map_err(|_| format!("{s}: {} isn't a number", words[i])) };
        let ids = |from: usize| -> Result<Vec<u32>, String> { words[from..].iter().map(|w| w.parse::<u32>().map_err(|_| format!("{s}: {w} isn't a number"))).collect() };
        // (The player's own kind of that id: when both players have a copy of
        // the same team, the id alone finds the first copy's.)
        let unit = |id: &str| g.unit_kind_index(faction, id).ok_or_else(|| format!("no unit called {id}"));
        match words.first().copied() {
            Some("build") => {
                let id = words.get(1).ok_or_else(|| format!("{s}: too short"))?;
                let kind = g.building_kind_index(faction, id).ok_or_else(|| format!("no building called {id}"))?;
                Ok(Command::Build { kind, x: num(2)? as i32, y: num(3)? as i32 })
            }
            Some("train") => {
                let job = match words.get(3) {
                    Some(r) => Some(resource(r)?),
                    None => None,
                };
                Ok(Command::Train { building: num(1)? as u32, unit: unit(words.get(2).ok_or_else(|| format!("{s}: too short"))?)?, job })
            }
            Some("research") => Ok(Command::Research { building: num(1)? as u32, research: words.get(2).ok_or_else(|| format!("{s}: too short"))?.to_string() }),
            Some("upgrade") => {
                let id = words.get(2).ok_or_else(|| format!("{s}: too short"))?;
                let into = g.building_kind_index(faction, id).ok_or_else(|| format!("no building called {id}"))?;
                Ok(Command::Upgrade { building: num(1)? as u32, into })
            }
            Some("change") => Ok(Command::Change { unit: num(1)? as u32, into: unit(words.get(2).ok_or_else(|| format!("{s}: too short"))?)? }),
            Some("job") => Ok(Command::Job { resource: resource(words.get(1).ok_or_else(|| format!("{s}: too short"))?)?, workers: ids(2)? }),
            Some("scout") => Ok(Command::Scout { units: ids(1)? }),
            Some("automate") => {
                let on = match words.get(1).copied() {
                    Some("on") => true,
                    Some("off") => false,
                    _ => return Err(format!("{s}: automate on or off?")),
                };
                Ok(Command::Automate { buildings: ids(2)?, on })
            }
            _ => Err(format!("{s}: not an order")),
        }
    }
}

/// An order, and when and by whom it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub tick: u64,
    pub player: u8,
    pub command: Command,
}

/// How a match ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    pub tick: u64,
    /// The winner, if there was one.
    pub winner: Option<u8>,
    /// The fingerprint of the game at the end (see `matches::outcome`), to check
    /// that the replay plays out the same.
    pub hash: u64,
}

/// A whole match: its setup, the people in it, and what they did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    pub setup: Setup,
    /// The players people played, by number.
    pub humans: Vec<u8>,
    pub entries: Vec<Entry>,
    pub end: Option<End>,
    /// Which version of the game recorded it.
    pub build: String,
    /// When it started, in seconds since 1970.
    pub started: u64,
}

impl Replay {
    /// A replay of a match between bots: its setup alone.
    pub fn of_setup(setup: Setup) -> Replay {
        Replay { setup, humans: Vec::new(), entries: Vec::new(), end: None, build: String::new(), started: 0 }
    }

    /// The lines before the orders.
    fn head(&self) -> String {
        let mut s = String::from("# Auto-RTS replay. Watch it with: autorts --replay THIS_FILE (or drop this file on autorts.exe)\n");
        s += "replay 1\n";
        s += &format!("build {}\n", if self.build.is_empty() { "unknown" } else { &self.build });
        s += &format!("started {}\n", self.started);
        s += &format!("setup {}\n", self.setup.to_line());
        // A player's own team: its file, a line at a time.
        for (i, team) in self.setup.teams.iter().enumerate() {
            let Team::Own(text) = team else { continue };
            for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
                s += &format!("team {} {line}\n", i + 1);
            }
        }
        // The match's own map: its file a row at a time, then its resources file.
        if let MapChoice::Own { text, resources } = &self.setup.map {
            for row in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
                s += &format!("map {row}\n");
            }
            for line in resources.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
                s += &format!("mapres {line}\n");
            }
        }
        for h in &self.humans {
            s += &format!("human {h}\n");
        }
        s
    }

    fn entry_line(g: &Game, e: &Entry) -> String {
        format!("{} {} {}\n", e.tick, e.player, e.command.to_text(g))
    }

    fn end_line(e: &End) -> String {
        match e.winner {
            Some(w) => format!("end {} winner {w} hash {:016x}\n", e.tick, e.hash),
            None => format!("end {} left hash {:016x}\n", e.tick, e.hash),
        }
    }

    /// The whole replay as text.
    pub fn to_text(&self) -> String {
        let Ok(g) = self.game() else { return self.head() };
        let mut s = self.head();
        for e in &self.entries {
            s += &Replay::entry_line(&g, e);
        }
        if let Some(e) = &self.end {
            s += &Replay::end_line(e);
        }
        s
    }

    /// A fresh game for the setup, to read kinds' ids against.
    fn game(&self) -> Result<Game, String> {
        Ok(self.setup.start()?.0)
    }

    /// Reads a replay. A file with only a setup line in it, as `tools match`
    /// saves, is a replay of a match between bots.
    pub fn parse(text: &str) -> Result<Replay, String> {
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        if lines.len() == 1 && !lines[0].starts_with("setup ") {
            return Ok(Replay::of_setup(Setup::from_line(lines[0])?));
        }
        let setup_line = lines.iter().find_map(|l| l.strip_prefix("setup ")).ok_or("no setup line")?;
        let mut setup = Setup::from_line(setup_line)?;
        for line in &lines {
            let Some(rest) = line.strip_prefix("team ") else { continue };
            let (player, text) = rest.split_once(' ').unwrap_or((rest, ""));
            let i = match player {
                "1" => 0,
                "2" => 1,
                _ => return Err(format!("{line}: no player {player}")),
            };
            let Team::Own(own) = &mut setup.teams[i] else { return Err(format!("{line}: the setup says player {player} has a test faction")) };
            own.push_str(text);
            own.push('\n');
        }
        if setup.teams.iter().any(|t| *t == Team::Own(String::new())) {
            return Err("a player's own team is missing from the replay".into());
        }
        if let MapChoice::Own { text, resources } = &mut setup.map {
            for line in &lines {
                if let Some(row) = line.strip_prefix("map ") {
                    text.push_str(row.trim());
                    text.push('\n');
                } else if let Some(rest) = line.strip_prefix("mapres ") {
                    resources.push_str(rest.trim());
                    resources.push('\n');
                }
            }
            if text.is_empty() {
                return Err("the match's own map is missing from the replay".into());
            }
        }
        let mut r = Replay::of_setup(setup);
        let g = r.game()?;
        for (n, line) in lines.iter().enumerate() {
            let (first, rest) = line.split_once(' ').unwrap_or((line, ""));
            match first {
                "replay" => {
                    if rest.trim() != "1" {
                        return Err(format!("replay version {rest} is newer than this game"));
                    }
                }
                "build" => r.build = rest.trim().to_string(),
                "started" => r.started = rest.trim().parse().unwrap_or(0),
                "setup" | "team" | "map" | "mapres" => {}
                "human" => r.humans.push(rest.trim().parse().map_err(|_| format!("line {}: bad player", n + 1))?),
                "end" => {
                    let w: Vec<&str> = rest.split_whitespace().collect();
                    let tick = w.first().and_then(|t| t.parse().ok()).ok_or(format!("line {}: bad end", n + 1))?;
                    let winner = match w.get(1) {
                        Some(&"winner") => w.get(2).and_then(|p| p.parse().ok()),
                        _ => None,
                    };
                    let hash = w.iter().position(|x| *x == "hash").and_then(|i| w.get(i + 1)).and_then(|h| u64::from_str_radix(h, 16).ok()).unwrap_or(0);
                    r.end = Some(End { tick, winner, hash });
                }
                _ => {
                    let tick: u64 = first.parse().map_err(|_| format!("line {}: {line}: not understood", n + 1))?;
                    let (player, order) = rest.split_once(' ').ok_or(format!("line {}: too short", n + 1))?;
                    let player: u8 = player.parse().map_err(|_| format!("line {}: bad player", n + 1))?;
                    if player != 1 && player != 2 {
                        return Err(format!("line {}: no player {player}", n + 1));
                    }
                    let faction = g.player(player).faction;
                    let command = Command::from_text(&g, faction, order).map_err(|e| format!("line {}: {e}", n + 1))?;
                    r.entries.push(Entry { tick, player, command });
                }
            }
        }
        Ok(r)
    }

    /// Reads a replay from a file, or from a setup line given in its place.
    pub fn load(file_or_line: &str) -> Result<Replay, String> {
        match std::fs::read_to_string(file_or_line) {
            Ok(text) => Replay::parse(&text).map_err(|e| format!("{file_or_line}: {e}")),
            Err(_) => Replay::parse(file_or_line),
        }
    }

    /// Plays it through without graphics, to its end, and says how it came out.
    pub fn play_through(&self) -> Result<Outcome, String> {
        let mut run = Runner::new(self.clone())?;
        while !run.over() {
            run.step();
        }
        // Orders given at the very end, after the last tick.
        run.apply_due();
        Ok(outcome(&run.game, run.game.winner()))
    }
}

/// A replay being played.
pub struct Runner {
    pub game: Game,
    pub bots: [Bot; 2],
    pub replay: Replay,
    next: usize,
}

impl Runner {
    pub fn new(replay: Replay) -> Result<Runner, String> {
        let (game, bots) = replay.setup.start()?;
        Ok(Runner { game, bots, replay, next: 0 })
    }

    /// Whether it's over: at the recorded end, or won. A replay with no end (the
    /// match was cut short) goes on with the bots alone, to its time limit or for
    /// an hour.
    pub fn over(&self) -> bool {
        let t = self.game.world.tick;
        match &self.replay.end {
            Some(e) => t >= e.tick,
            None => {
                // With no time limit, an hour.
                let limit = self.replay.setup.max_minutes as u64 * 60 * 24;
                let limit = if limit > 0 { limit } else { 60 * 60 * 24 };
                t >= limit || (t.is_multiple_of(24) && self.game.winner().is_some())
            }
        }
    }

    /// The orders given at this tick (or before: none are, but just in case).
    pub fn apply_due(&mut self) {
        let t = self.game.world.tick;
        while let Some(e) = self.replay.entries.get(self.next).filter(|e| e.tick <= t) {
            let e = e.clone();
            self.next += 1;
            // A refused order was refused when it was given too.
            let _ = e.command.apply(&mut self.game, &mut self.bots, e.player);
        }
    }

    /// One tick: the orders given at this tick, then the bots and the game, as the
    /// match was played.
    pub fn step(&mut self) {
        self.apply_due();
        step(&mut self.game, &mut self.bots);
    }
}

/// Writes a replay as the match is played.
pub struct Recorder {
    pub replay: Replay,
    pub path: Option<PathBuf>,
    file: Option<File>,
}

impl Recorder {
    /// Starts a replay for a match about to begin. With a path, it's written to
    /// that file as it goes; if the file can't be made, it's kept in memory only.
    pub fn new(setup: Setup, humans: Vec<u8>, build: &str, path: Option<&Path>) -> Recorder {
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let replay = Replay { setup, humans, entries: Vec::new(), end: None, build: build.to_string(), started };
        let mut file = path.and_then(|p| File::create(p).ok());
        if let Some(f) = file.as_mut() {
            let _ = f.write_all(replay.head().as_bytes());
            let _ = f.flush();
        }
        Recorder { replay, path: path.filter(|_| file.is_some()).map(Path::to_path_buf), file }
    }

    /// An order that was carried out.
    pub fn record(&mut self, g: &Game, player: u8, command: Command) {
        let e = Entry { tick: g.world.tick, player, command };
        if let Some(f) = self.file.as_mut() {
            let _ = f.write_all(Replay::entry_line(g, &e).as_bytes());
            let _ = f.flush();
        }
        self.replay.entries.push(e);
    }

    /// The match is over: won, lost, or left (no winner).
    pub fn finish(&mut self, g: &Game, winner: Option<u8>) {
        if self.replay.end.is_some() {
            return;
        }
        let e = End { tick: g.world.tick, winner, hash: outcome(g, winner).hash };
        if let Some(f) = self.file.as_mut() {
            let _ = f.write_all(Replay::end_line(&e).as_bytes());
            let _ = f.flush();
        }
        self.replay.end = Some(e);
    }
}

/// The next free name for a match in a folder: match-001, match-002 and so on.
pub fn next_name(dir: &Path) -> String {
    let taken = std::fs::read_dir(dir)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    name.strip_prefix("match-")?.split('.').next()?.parse::<u32>().ok()
                })
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0);
    format!("match-{:03}", taken + 1)
}
