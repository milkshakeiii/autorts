//! `tools league`: bots and teams played against each other, many matches at
//! once, without graphics.
//!
//! A team is `terran`, `zerg`, or a faction file (one made on the army-building
//! screen, or one of `data/teams/`). Two ways to run it:
//!
//! - **One bot** (`--bots v4`): the teams are what's compared. Every pair of
//!   teams plays, the same bot running both, from both starts. This is the
//!   balance run: teams priced the same should win about as often.
//! - **Two bots** (`--bots v4,v3`): the bots are what's compared. The first
//!   plays each team against the second playing each team (mirrors too), from
//!   both starts.
//! - **A bot against itself** (`--bots v4,v4 --same`): the map is what's
//!   compared. Each team plays itself, the one bot running both sides, so
//!   nothing differs but the start.
//!
//! Every report ends its table with the wins of whoever sat at each start
//! ("by start"), which is how even the map was, and of whoever was each
//! player ("by player"), which is how even the game and the bots were to the
//! two players' numbers. With `--same` each team's line says the same of its
//! own matches, since the total can hide them: one team's matches can all go
//! to start 1's side and another's to start 2's, and the two add up to a
//! level map (2026-12-13).
//!
//! The two can be told apart because half of every pairing's matches are
//! played on the map with its two starts' numbers exchanged (`MapChoice::
//! swapped`): the third and fourth of every four. On the map as drawn player
//! 1 always sits at start 1, so a side that wins more there has the better
//! start or the better number, and nothing says which. (Bot v4's matches on
//! Two fronts leaned east, and it took a day's tracing to find that part of
//! it went with the player: maps/README.md, "Found while drawing them", 3n.)
//! A lean past what chance allows is marked `LEANS` (twice the root of the
//! matches decided for the league's totals, three times for one team's own
//! line): design/even-sides.md says what to do about one.
//!
//! Each match also gives each side's economy (what it gathered a minute, what
//! it left unspent on average, how long its production waited on supply), so a
//! bot that plays a team badly shows up even when it wins.

use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use autorts_bot::matches::{MapChoice, Setup, step};
use autorts_bot::planner::worth;
use autorts_sim::world::TICKS_PER_SECOND;

/// A team: its name, and its faction file (`None` for the two built in).
#[derive(Clone)]
pub struct Team {
    pub name: String,
    /// What it was asked for as: `terran`, `zerg` or the file's path.
    pub spec: String,
    pub builtin: usize,
    pub text: Option<String>,
}

pub fn load_team(spec: &str) -> Result<Team, String> {
    match spec {
        "terran" => Ok(Team { name: "terran".into(), spec: spec.into(), builtin: 0, text: None }),
        "zerg" => Ok(Team { name: "zerg".into(), spec: spec.into(), builtin: 1, text: None }),
        path => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {path}: {e}"))?;
            autorts_sim::data::Faction::parse(&text).map_err(|e| format!("{path}: {e}"))?;
            let name = Path::new(path).file_stem().map_or(path.to_string(), |s| s.to_string_lossy().into_owned());
            Ok(Team { name, spec: spec.into(), builtin: 0, text: Some(text) })
        }
    }
}

/// Every faction file in a folder, by name.
pub fn teams_in(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect();
    out.sort();
    out
}

/// One side of a finished match.
#[derive(Clone, Copy, Debug, Default)]
pub struct SideStats {
    /// Matter and energy gathered a minute, over the match.
    pub gathered_per_min: f64,
    /// Matter and energy unspent, averaged over the match.
    pub bank: f64,
    /// Seconds a finished production slot waited on supply.
    pub blocked_s: f64,
    pub workers_peak: u32,
    /// The most its army was worth at once, in resources.
    pub army_peak: u32,
    pub lost: u32,
}

#[derive(Clone, Debug)]
pub struct Played {
    /// The first side's team and bot, the second's, and which player the
    /// first was: player 1 sits at start 1 on the map as drawn, and at start 2
    /// where the match was on the map with its starts' numbers exchanged
    /// (`swapped`).
    pub teams: [usize; 2],
    pub bots: [usize; 2],
    pub first_start: u8,
    pub swapped: bool,
    pub seed: u64,
    /// 0 the first side, 1 the second, `None` stalled.
    pub winner: Option<usize>,
    pub minutes: f64,
    pub sides: [SideStats; 2],
    pub real_s: f64,
}

pub fn setup_for(teams: &[Team], bots: &[String], m: (usize, usize, usize, usize, u8, u64), minutes: u32, map: &MapChoice) -> Setup {
    let (ta, tb, ba, bb, start, seed) = m;
    // Player 1 is whoever has start 1.
    let (t1, t2, b1, b2) = if start == 1 { (ta, tb, ba, bb) } else { (tb, ta, bb, ba) };
    Setup {
        factions: [teams[t1].builtin, teams[t2].builtin],
        bots: [bots[b1].clone(), bots[b2].clone()],
        seed,
        max_minutes: minutes,
        custom: [teams[t1].text.clone(), teams[t2].text.clone()],
        map: map.clone(),
    }
}

/// (TEMPORARY)
pub(crate) fn note15(g: &autorts_sim::game::Game, bots: &[autorts_bot::Bot; 2], seed: u64, key: &str, sides: [&str; 2]) {
    let tick = g.world.tick;
        if tick.is_multiple_of(15 * TICKS_PER_SECOND as u64)
            && let Ok(file) = std::env::var("PLAN5CSV")
        {
            use std::io::Write as _;
            let mut out = String::new();
            for (i, b) in bots.iter().enumerate() {
                let p = &g.players[i];
                let me = b.player;
                let mut army = String::new();
                let (mut worth_, mut workers) = (0, 0);
                for k in 0..g.units.len() {
                    let n = g.world.units.iter().filter(|u| u.owner == me && u.kind == k).count();
                    if !g.units[k].gather.is_empty() {
                        workers += n;
                    } else if n > 0 {
                        army += &format!("{}:{};", g.world.kinds[k].id, n as u32 * worth(&g, k));
                        worth_ += n as u32 * worth(&g, k);
                    }
                }
                let e = g.jobs.iter().filter(|(id, r)| **r == autorts_sim::data::Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == me)).count();
                let (mut slots, mut busy, mut spent) = (0, 0, String::new());
                for k in 0..g.building_kinds.len() {
                    let all: Vec<_> = g.buildings.iter().filter(|x| x.owner == me && x.kind == k).collect();
                    if all.is_empty() {
                        continue;
                    }
                    spent += &format!("{}:{};", g.building_kinds[k].id, all.len());
                    if g.building_kinds[k].trains.iter().any(|&u| g.units[u].gather.is_empty()) {
                        slots += all.iter().filter(|x| x.complete).count() * g.building_kinds[k].slots as usize;
                        busy += all.iter().map(|x| x.active.len()).sum::<usize>();
                    }
                }
                let plan = b.army_plan().iter().map(|(k, s)| format!("{}:{s};", g.world.kinds[*k].id)).collect::<String>();
                let mode = b.tactics.as_ref().map_or(String::new(), |t| format!("{:?}", t.mode));
                out += &format!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n", seed, key, tick / TICKS_PER_SECOND as u64, me, b.name, p.gathered_matter_milli / 1000, p.gathered_energy_milli / 1000, p.matter(), p.energy(), p.supply_used2 / 2, workers, e, p.lost, worth_, army, slots, busy, spent, plan + "|" + &mode + "|" + sides[i]);
            }
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap();
            f.write_all(out.as_bytes()).unwrap();
        }
}

/// Plays one match, sampling each side's economy every five seconds.
pub fn play(setup: &Setup) -> Result<(Option<u8>, f64, [SideStats; 2]), String> {
    let (mut g, mut bots) = setup.start()?;
    let limit = setup.max_minutes as u64 * 60 * TICKS_PER_SECOND as u64;
    let mut winner = None;
    let mut stats = [SideStats::default(); 2];
    let mut samples = 0u32;
    while g.world.tick < limit {
        step(&mut g, &mut bots);
        let tick = g.world.tick;
        note15(&g, &bots, setup.seed, &setup.custom[0].as_deref().map_or(0, str::len).to_string(), ["", ""]);
        if tick.is_multiple_of(5 * TICKS_PER_SECOND as u64) {
            samples += 1;
            for (i, s) in stats.iter_mut().enumerate() {
                let p = &g.players[i];
                s.bank += (p.matter() + p.energy()) as f64;
                let (mut workers, mut army) = (0u32, 0u32);
                for u in g.world.units.iter().filter(|u| u.owner == p.id) {
                    if !g.units[u.kind].gather.is_empty() {
                        workers += 1;
                    } else if !g.combat_kinds[u.kind].attacks.is_empty() || !g.combat_kinds[u.kind].abilities.is_empty() {
                        army += worth(&g, u.kind);
                    }
                }
                s.workers_peak = s.workers_peak.max(workers);
                s.army_peak = s.army_peak.max(army);
            }
        }
        if tick.is_multiple_of(TICKS_PER_SECOND as u64) {
            winner = g.winner();
            if winner.is_some() {
                break;
            }
        }
    }
    let minutes = g.world.tick as f64 / (60.0 * TICKS_PER_SECOND as f64);
    for (i, s) in stats.iter_mut().enumerate() {
        let p = &g.players[i];
        s.gathered_per_min = (p.gathered_matter_milli + p.gathered_energy_milli) as f64 / 1000.0 / minutes.max(0.1);
        s.bank /= samples.max(1) as f64;
        s.blocked_s = p.supply_blocked_ticks as f64 / TICKS_PER_SECOND as f64;
        s.lost = p.lost;
    }
    Ok((winner, minutes, stats))
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: tools league [--teams A,B,... | --dir DIR] [--bots BOT[,BOT]] [--games N] [--minutes N] [--seed N] [--map MAP] [--mirrors] [--same] [--quiet]\n       tools league --replay TEAM_A TEAM_B BOT_A BOT_B START SEED [MINUTES] [--map MAP] [--swapped] [--log] [--save FILE]\n  a team is terran, zerg or a faction file; --dir takes every .toml in a folder (default data/teams)\n  a map is a built-in map's name or a map file (its resources file beside it, ending .toml); default the demo map\n  --games is matches for each pairing (default 4); one bot compares the teams, two compare the bots\n  --same, with two bots: only matches where both play the same team"
    );
    ExitCode::FAILURE
}

/// Whether a difference between two counts is past what chance allows: more
/// than `roots` times the root of their sum. Twice is what chance alone gives
/// one time in twenty or so, and is asked of a league's two totals. Three
/// times is one in four hundred, and is asked of a team's own line, since a
/// league has two such figures for every team (at twice, a league of
/// seventeen teams marked two of them by chance alone).
fn leans(a: usize, b: usize, roots: f64) -> bool {
    let d = a.abs_diff(b) as f64;
    d > roots * ((a + b) as f64).sqrt()
}

/// "the difference N, where chance alone is worth M either way", and the mark
/// where it's past twice that.
fn chance(a: usize, b: usize) -> String {
    format!("the difference {}, where chance alone is worth {:.0} either way{}", a.abs_diff(b), ((a + b) as f64).sqrt(), if leans(a, b, 2.0) { "  <-- LEANS" } else { "" })
}

pub fn league(args: &[String]) -> ExitCode {
    let mut specs: Vec<String> = Vec::new();
    let mut bots: Vec<String> = vec!["v3".into()];
    let (mut games, mut minutes, mut seed) = (4usize, 30u32, 1u64);
    let mut mirrors = false;
    let mut same = false;
    let mut quiet = false;
    let mut replay: Option<Vec<String>> = None;
    // With --replay: on the map with its starts' numbers exchanged.
    let mut swapped = false;
    let mut log = false;
    // With --replay: a file to write the match to, for the game to show
    // (a match between bots is its setup, teams and all).
    let mut save: Option<String> = None;
    // The map every match is on, as the command line gave it.
    let mut map_arg: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().unwrap_or_default();
        match arg.as_str() {
            "--teams" => specs.extend(value().split(',').filter(|s| !s.is_empty()).map(str::to_string)),
            "--dir" => specs.extend(teams_in(Path::new(&value()))),
            "--bots" => bots = value().split(',').map(str::to_string).collect(),
            "--games" => games = value().parse().unwrap_or(4),
            "--minutes" => minutes = value().parse().unwrap_or(30),
            "--seed" => seed = value().parse().unwrap_or(1),
            "--mirrors" => mirrors = true,
            "--same" => same = true,
            "--quiet" => quiet = true,
            "--log" => log = true,
            "--swapped" => swapped = true,
            "--save" => save = Some(value()),
            "--map" => map_arg = Some(value()),
            "--replay" => replay = Some((0..6).map(|_| value()).collect()),
            n if replay.is_some() && n.parse::<u32>().is_ok() => minutes = n.parse().unwrap_or(30),
            _ => return usage(),
        }
    }
    let map = match map_arg.as_deref().map(MapChoice::from_arg) {
        None => MapChoice::default(),
        Some(Ok(map)) => map,
        Some(Err(e)) => {
            eprintln!("league: {e}");
            return ExitCode::FAILURE;
        }
    };
    let swapped_map = match map.swapped() {
        Ok(m) => m,
        Err(e) => {
            eprintln!("league: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(r) = replay {
        let map = if swapped { &swapped_map } else { &map };
        let run = || -> Result<(), String> {
            let teams = vec![load_team(&r[0])?, load_team(&r[1])?];
            let bots = vec![r[2].clone(), r[3].clone()];
            let start: u8 = r[4].parse().map_err(|_| "START is 1 or 2".to_string())?;
            let seed: u64 = r[5].parse().map_err(|_| "SEED is a number".to_string())?;
            let setup = setup_for(&teams, &bots, (0, 1, 0, 1, start, seed), minutes, map);
            if let Some(file) = &save {
                std::fs::write(file, autorts_bot::replay::Replay::of_setup(setup.clone()).to_text()).map_err(|e| format!("{file}: {e}"))?;
                println!("saved {file}: watch it with autorts --replay {file}");
            }
            crate::one_match(&setup, log)
        };
        return match run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("league: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if specs.is_empty() {
        specs = teams_in(Path::new("data/teams"));
        specs.extend(["terran".to_string(), "zerg".to_string()]);
    }
    if bots.is_empty() || bots.len() > 2 {
        return usage();
    }
    let teams: Vec<Team> = match specs.iter().map(|s| load_team(s)).collect() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("league: {e}");
            return ExitCode::FAILURE;
        }
    };
    let n = teams.len();
    // The matches: (first team, second team, first bot, second bot, which
    // player the first is, seed), and whether it's on the map with its starts'
    // numbers exchanged. Of every four of a pairing the first side is player
    // 1, 2, 1, 2 and the map as drawn, as drawn, exchanged, exchanged: so
    // each side has each start as each player.
    type Match = (usize, usize, usize, usize, u8, u64);
    let mut list: Vec<(Match, bool)> = Vec::new();
    let two = bots.len() == 2;
    for a in 0..n {
        for b in 0..n {
            // One bot: each pair of teams once (the starts swap sides); mirrors
            // only when asked for. Two bots: every team against every team.
            if (!two && (a > b || (a == b && !mirrors))) || (two && same && a != b) {
                continue;
            }
            for k in 0..games {
                let start = if k % 2 == 0 { 1 } else { 2 };
                list.push(((a, b, 0, if two { 1 } else { 0 }, start, seed + (list.len() as u64)), k % 4 >= 2));
            }
        }
    }
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<Played>> = Mutex::new(Vec::new());
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(m, swapped)) = list.get(i) else { break };
                    let setup = setup_for(&teams, &bots, m, minutes, if swapped { &swapped_map } else { &map });
                    let _turn = crate::drafts::Turn::take(threads.saturating_sub(4).max(1));
                    let t0 = Instant::now();
                    match play(&setup) {
                        Ok((winner, mins, sides)) => {
                            let (ta, tb, ba, bb, start, seed) = m;
                            // Sides as (first, second), whichever start each had.
                            let first = if start == 1 { 0 } else { 1 };
                            let winner = winner.map(|w| if (w as usize - 1) == first { 0 } else { 1 });
                            let sides = [sides[first], sides[1 - first]];
                            results.lock().unwrap().push(Played { teams: [ta, tb], bots: [ba, bb], first_start: start, swapped, seed, winner, minutes: mins, sides, real_s: t0.elapsed().as_secs_f64() });
                        }
                        Err(e) => *failed.lock().unwrap() = Some(e),
                    }
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if !quiet && d.is_multiple_of(threads.max(8)) {
                        eprintln!("  {d} of {} played, {:.0} s", list.len(), started.elapsed().as_secs_f64());
                    }
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        eprintln!("league: {e}");
        return ExitCode::FAILURE;
    }
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|r| r.seed);
    report(&teams, &bots, &results, minutes, started.elapsed().as_secs_f64(), two && same, map_arg.as_deref());
    ExitCode::SUCCESS
}

/// `tools mirror`: matches played beside their images, to find where the game
/// or a bot treats one side of a map unlike the other
/// (`autorts_bot::mirror`). Each team plays itself, or the two teams given
/// play each other; what's printed is the first tick a match and its image
/// differed and what differed there, or that they never did.
pub fn mirror(args: &[String]) -> ExitCode {
    use autorts_bot::mirror::{beside_its_image, with_players_exchanged};
    let mut specs: Vec<String> = Vec::new();
    let mut bots: Vec<String> = vec!["v5".into()];
    let (mut seconds, mut seed, mut seeds) = (120u32, 1u64, 1u64);
    let mut exchanged = false;
    let mut against = false;
    let mut drafts = 0usize;
    let mut maps: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().unwrap_or_default();
        match arg.as_str() {
            "--drafts" => drafts = value().parse().unwrap_or(4),
            "--teams" => specs.extend(value().split(',').filter(|s| !s.is_empty()).map(str::to_string)),
            "--dir" => specs.extend(teams_in(Path::new(&value()))),
            "--bots" => bots = value().split(',').map(str::to_string).collect(),
            "--seconds" => seconds = value().parse().unwrap_or(120),
            "--seed" => seed = value().parse().unwrap_or(1),
            "--seeds" => seeds = value().parse().unwrap_or(1),
            "--map" => maps.extend(value().split(',').map(str::to_string)),
            "--exchanged" => exchanged = true,
            "--against" => against = true,
            _ => {
                eprintln!(
                    "usage: tools mirror [--teams A,B,... | --dir DIR] [--bots BOT[,BOT]] [--map MAP[,MAP]] [--seconds N] [--seed N] [--seeds N] [--against] [--exchanged] [--drafts N]\n  each team plays itself beside the match's image (each player at the other start), and the first tick the two differ is printed\n  --against: the first team plays the second\n  --exchanged: beside the match with the two sides' player numbers exchanged instead\n  --drafts N: N pairs of drafted decks against each other, on each map (the pairs of `tools drafts --seed N`), and teams only if they're given too\n  default: every team of data/teams and the two built in, bot v4, Two fronts and Causeways (the maps that are exactly their own image), 120 seconds, one seed"
                );
                return ExitCode::FAILURE;
            }
        }
    }
    if specs.is_empty() && drafts == 0 {
        specs = teams_in(Path::new("data/teams"));
        specs.extend(["terran".to_string(), "zerg".to_string()]);
    }
    if maps.is_empty() {
        maps = vec!["two-fronts".into(), "causeways".into()];
    }
    if bots.len() == 1 {
        bots.push(bots[0].clone());
    }
    let run = || -> Result<bool, String> {
        let teams: Vec<Team> = specs.iter().map(|s| load_team(s)).collect::<Result<_, _>>()?;
        let pairs: Vec<(usize, usize)> = if against { vec![(0, 1.min(teams.len() - 1))] } else { (0..teams.len()).map(|t| (t, t)).collect() };
        // Who plays whom, where, and the match.
        let mut list: Vec<(String, Setup)> = Vec::new();
        for map in &maps {
            for &(a, b) in &pairs {
                for k in 0..seeds {
                    let setup = setup_for(&teams, &bots, (a, b, 0, 1, 1, seed + k), 30, &MapChoice::from_arg(map)?);
                    let who = if a == b { teams[a].name.clone() } else { format!("{} against {}", teams[a].name, teams[b].name) };
                    list.push((format!("{map}, {who}, seed {}", seed + k), setup));
                }
            }
            for n in 0..drafts {
                let (decks, _) = crate::drafts::pair(n, seed, None, None);
                let of = |i: usize| &autorts_sim::cards::setups()[decks[i].setup].id;
                list.push((format!("{map}, pair {n} of seed {seed} ({} against {})", of(0), of(1)), crate::drafts::setup_of(&decks, [&bots[0], &bots[1]], map, seed + n as u64, 30)));
            }
        }
        let next = AtomicUsize::new(0);
        let out: Mutex<Vec<(usize, String, bool)>> = Mutex::new(Vec::new());
        let failed: Mutex<Option<String>> = Mutex::new(None);
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some((who, setup)) = list.get(i) else { break };
                        let play = || -> Result<(String, bool), String> {
                            // (Taking turns with whatever else is playing matches on this machine.)
                            let _turn = crate::drafts::Turn::take(threads.saturating_sub(4).max(1));
                            let found = if exchanged { with_players_exchanged(setup, seconds)? } else { beside_its_image(setup, seconds)? };
                            Ok(match found {
                                None => (format!("{who}: the same for {seconds} s"), true),
                                Some(d) => (format!("{who}: differ {d}"), false),
                            })
                        };
                        match play() {
                            Ok((line, same)) => out.lock().unwrap().push((i, line, same)),
                            Err(e) => *failed.lock().unwrap() = Some(e),
                        }
                    }
                });
            }
        });
        if let Some(e) = failed.into_inner().unwrap() {
            return Err(e);
        }
        let mut out = out.into_inner().unwrap();
        out.sort();
        for (_, line, _) in &out {
            println!("{line}");
        }
        let same = out.iter().filter(|o| o.2).count();
        println!("{same} of {} matches were the same as {} for {seconds} s", out.len(), if exchanged { "with the players' numbers exchanged" } else { "their images" });
        Ok(same == out.len())
    };
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("mirror: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Won, lost, stalled.
#[derive(Clone, Copy, Default)]
struct Tally {
    w: u32,
    l: u32,
    s: u32,
    minutes: f64,
}

impl Tally {
    fn n(&self) -> u32 {
        self.w + self.l + self.s
    }
    /// Wins, with a stall as half of one, in percent.
    fn score(&self) -> f64 {
        100.0 * (self.w as f64 + self.s as f64 / 2.0) / self.n().max(1) as f64
    }
    fn add(&mut self, r: &Played, side: usize) {
        match r.winner {
            Some(w) if w == side => self.w += 1,
            Some(_) => self.l += 1,
            None => self.s += 1,
        }
        self.minutes += r.minutes;
    }
}

fn report(teams: &[Team], bots: &[String], results: &[Played], minutes: u32, real: f64, same: bool, map: Option<&str>) {
    let n = teams.len();
    let two = bots.len() == 2;
    let width = teams.iter().map(|t| t.name.len()).max().unwrap_or(6).max(6);
    let on = map.map_or(String::new(), |m| format!(" on the map {m},"));
    println!("{} matches{on} {minutes} min limit, {real:.0} s real", results.len());
    if two {
        println!("{} (rows, its team) against {} (columns, its team): won-lost-stalled", bots[0], bots[1]);
    } else {
        println!("{} on both sides; row team against column team: won-lost-stalled", bots[0]);
    }
    // The grid.
    let mut grid = vec![vec![Tally::default(); n]; n];
    for r in results {
        grid[r.teams[0]][r.teams[1]].add(r, 0);
        if !two && r.teams[0] != r.teams[1] {
            grid[r.teams[1]][r.teams[0]].add(r, 1);
        }
    }
    // The wins of whoever was a player, and of whoever sat at a start (as
    // the map's drawn): in every match, or in one team's matches against itself.
    let was = |r: &Played, w: usize| if w == 0 { r.first_start } else { 3 - r.first_start };
    let won_as = |player: u8, team: Option<usize>| results.iter().filter(|r| team.is_none_or(|t| r.teams == [t, t]) && r.winner.is_some_and(|w| was(r, w) == player)).count();
    let won_from = |start: u8, team: Option<usize>| {
        let sat = |r: &Played, w: usize| if r.swapped { 3 - was(r, w) } else { was(r, w) };
        results.iter().filter(|r| team.is_none_or(|t| r.teams == [t, t]) && r.winner.is_some_and(|w| sat(r, w) == start)).count()
    };
    if same {
        // Both bots with the same team each time: one line a team.
        println!("  {:<width$}  won-lost-stalled    score  minutes  start 1's side-start 2's  player 1-player 2", "");
        for a in 0..n {
            let t = grid[a][a];
            let (s, p) = ((won_from(1, Some(a)), won_from(2, Some(a))), (won_as(1, Some(a)), won_as(2, Some(a))));
            let mark = |x: (usize, usize)| format!("{}-{}{}", x.0, x.1, if leans(x.0, x.1, 3.0) { " LEANS" } else { "" });
            println!("  {:<width$}  {:>16}   {:>5.0}%  {:>7.1}  {:>24}  {:>17}", teams[a].name, format!("{}-{}-{}", t.w, t.l, t.s), t.score(), t.minutes / t.n().max(1) as f64, mark(s), mark(p));
        }
    } else {
        print!("  {:<width$}", "");
        for t in teams {
            print!(" {:>9.9}", t.name);
        }
        println!("    score  stalled  minutes");
    }
    for a in 0..n {
        if same {
            break;
        }
        print!("  {:<width$}", teams[a].name);
        let mut row = Tally::default();
        for b in 0..n {
            let t = grid[a][b];
            if t.n() == 0 {
                print!(" {:>9}", "-");
            } else {
                print!(" {:>9}", format!("{}-{}-{}", t.w, t.l, t.s));
                row.w += t.w;
                row.l += t.l;
                row.s += t.s;
                row.minutes += t.minutes;
            }
        }
        println!("   {:>5.0}%  {:>6.0}%  {:>7.1}", row.score(), 100.0 * row.s as f64 / row.n().max(1) as f64, row.minutes / row.n().max(1) as f64);
    }
    if two && !same {
        // The second bot's teams, down the columns.
        print!("  {:<width$}", format!("{} score", bots[1]));
        for b in 0..n {
            let mut col = Tally::default();
            for row in grid.iter() {
                let t = row[b];
                col.w += t.l;
                col.l += t.w;
                col.s += t.s;
            }
            print!(" {:>8.0}%", col.score());
        }
        println!();
    }
    if two {
        let mut all = Tally::default();
        for r in results {
            all.add(r, 0);
        }
        // (How far chance alone could move that: two standard errors of the
        // score, each match counting 1, a half or 0. Eight matches between
        // two copies of one bot have come out 2-6.)
        let n = all.n().max(1) as f64;
        let mean = all.score() / 100.0;
        let spread = ((all.w as f64 * (1.0 - mean).powi(2) + all.s as f64 * (0.5 - mean).powi(2) + all.l as f64 * mean.powi(2)) / n).sqrt();
        println!(
            "  {} against {}: {} won, {} lost, {} stalled of {} ({:.0}%, a stall counting half; chance alone moves that by {:.0} points either way)",
            bots[0],
            bots[1],
            all.w,
            all.l,
            all.s,
            all.n(),
            all.score(),
            200.0 * spread / n.sqrt()
        );
        for start in 1..=2u8 {
            let mut t = Tally::default();
            for r in results.iter().filter(|r| r.first_start == start) {
                t.add(r, 0);
            }
            println!("    from start {start}: {}-{}-{}", t.w, t.l, t.s);
        }
    }
    // How even the map is: the wins of whoever sat at each start. (A pair of
    // teams plays from both starts, so one team's strength doesn't lean it.)
    // And how even the game and the bots are to the two players' numbers.
    // (Half of each pairing's matches are on the map with its starts' numbers
    // exchanged, so the two aren't the same count.)
    let (s, p) = ((won_from(1, None), won_from(2, None)), (won_as(1, None), won_as(2, None)));
    println!("  by start: start 1's side won {}, start 2's side {}, {} stalled; {}", s.0, s.1, results.iter().filter(|r| r.winner.is_none()).count(), chance(s.0, s.1));
    println!("  by player: player 1 won {}, player 2 {}; {}", p.0, p.1, chance(p.0, p.1));
    if results.iter().all(|r| !r.swapped) || results.iter().all(|r| r.swapped) {
        println!("    (every match had the same player at each start, so these two are one count: play four or more of each pairing)");
    }
    // How each bot ran each team's economy.
    println!("economy, by bot and team: gathered a minute, unspent on average, seconds blocked on supply, most workers, biggest army (worth), units lost");
    for (bi, bot) in bots.iter().enumerate() {
        for (ti, team) in teams.iter().enumerate() {
            let mut sum = SideStats::default();
            let mut k = 0u32;
            for r in results {
                for side in 0..2 {
                    if r.teams[side] == ti && r.bots[side] == bi {
                        let s = &r.sides[side];
                        sum.gathered_per_min += s.gathered_per_min;
                        sum.bank += s.bank;
                        sum.blocked_s += s.blocked_s;
                        sum.workers_peak += s.workers_peak;
                        sum.army_peak += s.army_peak;
                        sum.lost += s.lost;
                        k += 1;
                    }
                }
            }
            if k == 0 {
                continue;
            }
            let k = k as f64;
            println!(
                "  {bot:<4} {:<width$}  {:>6.0}/min  {:>6.0} unspent  {:>5.0} s blocked  {:>3.0} workers  {:>6.0} army  {:>4.0} lost",
                team.name,
                sum.gathered_per_min / k,
                sum.bank / k,
                sum.blocked_s / k,
                sum.workers_peak as f64 / k,
                sum.army_peak as f64 / k,
                sum.lost as f64 / k
            );
        }
    }
    // What to look at: stalls and the first bot's losses, each as a command
    // that plays it again.
    let again = |r: &Played| {
        let spec = |t: &Team| t.spec.clone();
        let on = map.map_or(String::new(), |m| format!(" --map {m}"));
        format!("--replay {} {} {} {} {} {} {minutes}{on}{}", spec(&teams[r.teams[0]]), spec(&teams[r.teams[1]]), bots[r.bots[0]], bots[r.bots[1]], r.first_start, r.seed, if r.swapped { " --swapped" } else { "" })
    };
    let stalled: Vec<&Played> = results.iter().filter(|r| r.winner.is_none()).collect();
    for r in stalled.iter().take(40) {
        println!("  stalled: {}", again(r));
    }
    if two {
        for r in results.iter().filter(|r| r.winner == Some(1)).take(40) {
            println!("  lost: {} ({:.1} min)", again(r), r.minutes);
        }
    }
    let slow = results.iter().map(|r| r.real_s).fold(0.0, f64::max);
    println!("  slowest match: {slow:.0} s real");
}
