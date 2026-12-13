//! How long the game's thread is held each tick of a match: both bots' turns
//! and the game's own step, as the window runs them.
//!
//!     ticktime "<setup line>" [--team1 FILE] [--team2 FILE] [--map MAP] [--helpers N] [--speed X] [--list MS]
//!
//! `--map MAP` plays it on another map: a built-in map's name, or a map file.
//! `--helpers N` tries the fights that are asked about ahead of time on N
//! helper threads, as the window does. `--speed X` paces the match as the
//! window would at X times normal speed (24 ticks a second at 1), so helper
//! threads get the time they'd really have; without it the match runs flat
//! out, which with helper threads only shows what waiting for them costs.
//! `--list MS` prints every tick longer than that.

use std::time::{Duration, Instant};

use autorts_bot::matches::Setup;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut line = None;
    let (mut teams, mut helpers, mut speed, mut list) = ([None, None], 0usize, 0.0f64, f64::MAX);
    let mut map = None;
    let mut i = 0;
    while i < args.len() {
        let value = || args.get(i + 1).unwrap_or_else(|| panic!("{} needs a value", args[i])).clone();
        match args[i].as_str() {
            "--team1" => teams[0] = Some(value()),
            "--team2" => teams[1] = Some(value()),
            "--map" => map = Some(value()),
            "--helpers" => helpers = value().parse().expect("--helpers N"),
            "--speed" => speed = value().parse().expect("--speed X"),
            "--list" => list = value().parse().expect("--list MS"),
            _ => {
                line = Some(args[i].clone());
                i += 1;
                continue;
            }
        }
        i += 2;
    }
    let mut setup = Setup::from_line(&line.expect("a setup line")).expect("setup");
    for (i, t) in teams.iter().enumerate() {
        if let Some(path) = t {
            setup.custom[i] = Some(std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}")));
        }
    }
    if let Some(map) = &map {
        setup.map = autorts_bot::matches::MapChoice::from_arg(map).unwrap_or_else(|e| panic!("{e}"));
    }
    if helpers > 0 {
        autorts_bot::fight::use_helpers(helpers);
    }
    let (mut g, mut bots) = setup.start().expect("start");
    let limit = setup.max_minutes as u64 * 60 * 24;
    let every = if speed > 0.0 { Some(Duration::from_secs_f64(1.0 / 24.0 / speed)) } else { None };
    let mut times: Vec<f64> = Vec::new();
    // (The same split three ways: each bot's turn, and the game's own step.)
    let mut parts: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut winner = None;
    // (What the game's own step grows with: the most units there were at once.)
    let mut most_units = 0;
    let began = Instant::now();
    let mut due = began;
    while g.world.tick < limit {
        if let Some(every) = every {
            // As the window does: a tick when it's due; after a long one, the
            // next straight away, and no catching up beyond that.
            let now = Instant::now();
            if now < due {
                std::thread::sleep(due - now);
            }
            due = due.max(Instant::now() - every) + every;
        }
        // (As `matches::step` has it: both bots, then the game.)
        let t = Instant::now();
        let mut part = [0.0; 3];
        for (i, b) in bots.iter_mut().enumerate() {
            let t = Instant::now();
            b.act(&mut g);
            part[i] = t.elapsed().as_secs_f64() * 1000.0;
        }
        let t2 = Instant::now();
        g.step();
        part[2] = t2.elapsed().as_secs_f64() * 1000.0;
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if ms > list {
            println!("  tick {:6} ({:5.1} min): {ms:6.1} ms (bots {:.1} and {:.1}, the game's step {:.1})", g.world.tick, g.world.tick as f64 / 1440.0, part[0], part[1], part[2]);
        }
        times.push(ms);
        most_units = most_units.max(g.world.units.len());
        for (i, p) in part.into_iter().enumerate() {
            parts[i].push(p);
        }
        if g.world.tick.is_multiple_of(24) {
            winner = g.winner();
            if winner.is_some() {
                break;
            }
        }
    }
    let out = autorts_bot::matches::outcome(&g, winner);
    let over = |ms: f64| times.iter().filter(|&&t| t > ms).count();
    let mut sorted = times.clone();
    sorted.sort_by(f64::total_cmp);
    let (asked, waited, waiting) = autorts_bot::fight::waits();
    println!(
        "{} | helpers {helpers} speed {speed} | {:.1} min, winner {:?}, state {:016x} | most units at once {most_units} | {:.0} s real",
        setup.to_line(),
        out.minutes(),
        out.winner,
        out.hash,
        began.elapsed().as_secs_f64()
    );
    println!(
        "  ticks {} | over 10 ms {} | over 20 ms {} | over 42 ms {} | over 100 ms {} | longest {:.1} ms | mean {:.2} ms | all of it {:.1} s",
        times.len(),
        over(10.0),
        over(20.0),
        over(42.0),
        over(100.0),
        sorted.last().copied().unwrap_or(0.0),
        times.iter().sum::<f64>() / times.len().max(1) as f64,
        times.iter().sum::<f64>() / 1000.0
    );
    for (name, part) in ["bot 1's turns", "bot 2's turns", "the game's own step"].into_iter().zip(&parts) {
        let over = |ms: f64| part.iter().filter(|&&t| t > ms).count();
        println!(
            "    {name}: over 10 ms {} | over 20 ms {} | over 42 ms {} | longest {:.1} ms | all of it {:.1} s",
            over(10.0),
            over(20.0),
            over(42.0),
            part.iter().copied().fold(0.0, f64::max),
            part.iter().sum::<f64>() / 1000.0
        );
    }
    println!("  fights asked about ahead of time: {asked}, of which the game waited for {waited} ({:.1} ms in all)", waiting.as_secs_f64() * 1000.0);
}
