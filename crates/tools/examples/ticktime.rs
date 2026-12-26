//! How long the game's thread is held each tick of a match: both bots' turns
//! and the game's own step, as the window runs them.
//!
//!     ticktime "<setup line>" [--team1 FILE] [--team2 FILE] [--drafted SEED,PAIR] [--map MAP]
//!              [--helpers N] [--reckon N [--slower X]] [--speed X] [--list MS]
//!
//! `--drafted SEED,PAIR` gives the two sides the decks, and the match the map
//! and the seed, of that pair of `tools drafts --seed SEED`; the setup line
//! then says only the bots and the minutes.
//! `--map MAP` plays it on another map: a built-in map's name, or a map file.
//! `--helpers N` tries the fights that are asked about ahead of time on N
//! helper threads, as the window does. `--speed X` paces the match as the
//! window would at X times normal speed (24 ticks a second at 1), so helper
//! threads get the time they'd really have; without it the match runs flat
//! out, which with helper threads only shows what waiting for them costs.
//! `--reckon N` plays it flat out with no helper threads, times what's asked
//! about by itself, and works out from that how long the game would have
//! waited at the given speed (1 if none is) with N of them: a whole match's
//! pauses in a minute or two, where playing it at its own speed takes as long
//! as the match. (It takes each helper to be as quick as this thread, or with
//! `--slower X` that many times slower, for a slower machine or a busy one.)
//! `--list MS` prints every tick longer than that, with what it waited for.
//!
//! A long tick is put down to the most of it: waiting for an answer (and to
//! which question), the bots' own thinking on the spot, or the game's step.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use autorts_bot::fight::{self, Watched};
use autorts_bot::matches::{MapChoice, Setup, Team};
use autorts_sim::cards::{self, Deck};
use autorts_sim::game::MAPS;

/// A tick, in thousandths of a second: each bot's turn and the game's own step, and the
/// part of the bots' turns that was waiting, by what was waited for.
struct Tick {
    parts: [f64; 3],
    waited: Vec<(String, usize, f64)>,
}

impl Tick {
    fn all(&self) -> f64 {
        self.parts.iter().sum()
    }

    fn waiting(&self) -> f64 {
        self.waited.iter().map(|w| w.2).sum()
    }

    fn thinking(&self) -> f64 {
        self.parts[0] + self.parts[1] - self.waiting()
    }

    /// What most of it was.
    fn mostly(&self) -> String {
        let (w, t, s) = (self.waiting(), self.thinking(), self.parts[2]);
        if w >= t && w >= s {
            let longest = self.waited.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
            format!("waiting: {}", longest.0)
        } else if t >= s {
            "thinking".into()
        } else {
            "the game's step".into()
        }
    }
}

/// Helper threads as they'd have been, for `--reckon`: what each does is known only by how long
/// it took here.
struct Reckoned {
    /// When each is free again.
    free: Vec<f64>,
    /// What nobody's begun on, oldest first: its number, when it was asked, how long it takes.
    waiting: VecDeque<(u64, f64, f64)>,
    done: BTreeMap<u64, f64>,
}

impl Reckoned {
    /// How long somebody coming for an answer at `now` waits for it: as `fight::Answer::take`
    /// has it, what's not been begun on by then is done by the one who came.
    fn wait(&mut self, n: u64, now: f64) -> f64 {
        while let Some(&(job, asked, takes)) = self.waiting.front() {
            let helper = self.free.iter_mut().min_by(|a, b| a.total_cmp(b)).expect("a helper");
            if helper.max(asked) > now {
                break;
            }
            *helper = helper.max(asked) + takes;
            self.done.insert(job, *helper);
            self.waiting.pop_front();
        }
        match self.waiting.iter().position(|w| w.0 == n) {
            Some(i) => self.waiting.remove(i).unwrap().2,
            None => (self.done.remove(&n).unwrap_or(now) - now).max(0.0),
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut line = None;
    let (mut teams, mut helpers, mut reckon, mut speed, mut list) = ([None, None], 0usize, 0usize, 0.0f64, f64::MAX);
    let (mut map, mut drafted, mut slower) = (None, None, 1.0f64);
    let mut i = 0;
    while i < args.len() {
        let value = || args.get(i + 1).unwrap_or_else(|| panic!("{} needs a value", args[i])).clone();
        match args[i].as_str() {
            "--team1" => teams[0] = Some(value()),
            "--team2" => teams[1] = Some(value()),
            "--drafted" => drafted = Some(value().split_once(',').map(|(s, n)| (s.parse::<u64>().expect("--drafted SEED,PAIR"), n.parse::<usize>().expect("--drafted SEED,PAIR"))).expect("--drafted SEED,PAIR")),
            "--map" => map = Some(value()),
            "--helpers" => helpers = value().parse().expect("--helpers N"),
            "--reckon" => reckon = value().parse().expect("--reckon N"),
            "--slower" => slower = value().parse().expect("--slower X"),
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
    if let Some((seed, n)) = drafted {
        // (As `drafts::pair` and `drafts::setup_of` have it, the first match of the pair.)
        let setups = cards::setups().len();
        let s = (seed << 20) + n as u64 * 2;
        let decks = [Deck::drafted_on(n % setups, s), Deck::drafted_on((n + n / setups) % setups, s + 1)];
        setup.teams = [0, 1].map(|i| Team::Own(cards::faction(&decks[i]).expect("a deck's faction").to_toml()));
        setup.map = MapChoice::Named(MAPS[n % MAPS.len()].0.to_string());
        setup.seed = seed + n as u64;
    }
    for (i, t) in teams.iter().enumerate() {
        if let Some(path) = t {
            setup.teams[i] = Team::Own(std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}")));
        }
    }
    if let Some(map) = &map {
        setup.map = MapChoice::from_arg(map).unwrap_or_else(|e| panic!("{e}"));
    }
    if helpers > 0 && reckon == 0 {
        fight::use_helpers(helpers);
    }
    fight::watch();
    let (mut g, mut bots) = setup.start().expect("start");
    let limit = setup.max_minutes as u64 * 60 * 24;
    let pace = if speed > 0.0 { speed } else { 1.0 };
    let every = if speed > 0.0 && reckon == 0 { Some(Duration::from_secs_f64(1.0 / 24.0 / speed)) } else { None };
    let mut ticks: Vec<Tick> = Vec::new();
    let mut winner = None;
    // (What the game's own step grows with: the most units there were at once.)
    let mut most_units = 0;
    // What's been asked about and not yet taken: what it is, and how many units are in it.
    let mut asked: BTreeMap<u64, (String, usize)> = BTreeMap::new();
    // Of each question: how often it was asked, the units in it (all, and the most), how long
    // it took (all, and the longest), how often it was waited for, and for how long in all.
    let mut questions: BTreeMap<String, (usize, usize, usize, f64, f64, usize, f64)> = BTreeMap::new();
    // For `--reckon`: the time the match has got to, and the helpers.
    let (mut clock, mut reckoned) = (0.0f64, Reckoned { free: vec![0.0; reckon], waiting: VecDeque::new(), done: BTreeMap::new() });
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
        clock = clock.max(ticks.len() as f64 * 1000.0 / 24.0 / pace);
        // (As `matches::step` has it: both bots, then the game.)
        let mut tick = Tick { parts: [0.0; 3], waited: Vec::new() };
        for (i, b) in bots.iter_mut().enumerate() {
            let t = Instant::now();
            b.act(&mut g);
            tick.parts[i] = t.elapsed().as_secs_f64() * 1000.0;
            for w in fight::watched() {
                match w {
                    Watched::Asked { n, what, units } => {
                        let what = what.trim_matches('"').to_string();
                        let q = questions.entry(what.clone()).or_default();
                        *q = (q.0 + 1, q.1 + units, q.2.max(units), q.3, q.4, q.5, q.6);
                        asked.insert(n, (what, units));
                    }
                    Watched::Worked { n, took } => {
                        let took = took.as_secs_f64() * 1000.0;
                        let Some(a) = asked.get(&n) else { continue };
                        let q = questions.entry(a.0.clone()).or_default();
                        *q = (q.0, q.1, q.2, q.3 + took, q.4.max(took), q.5, q.6);
                        if reckon > 0 {
                            tick.parts[i] -= took;
                            reckoned.waiting.push_back((n, clock, took * slower));
                        }
                    }
                    Watched::Taken { n, waited } => {
                        let Some((what, units)) = asked.remove(&n) else { continue };
                        let mut waited = waited.as_secs_f64() * 1000.0;
                        if reckon > 0 {
                            waited = reckoned.wait(n, clock + tick.waiting());
                            tick.parts[i] += waited;
                        }
                        if waited > 0.0 {
                            let q = questions.entry(what.clone()).or_default();
                            *q = (q.0, q.1, q.2, q.3, q.4, q.5 + 1, q.6 + waited);
                            tick.waited.push((what, units, waited));
                        }
                    }
                }
            }
        }
        let t = Instant::now();
        g.step();
        tick.parts[2] = t.elapsed().as_secs_f64() * 1000.0;
        if tick.all() > list {
            let waits: Vec<String> = tick.waited.iter().map(|(what, units, ms)| format!("{what}, {units} units, {ms:.1} ms")).collect();
            println!(
                "  tick {:6} ({:5.1} min), {} units: {:6.1} ms (bots {:.1} and {:.1}, the game's step {:.1}){}",
                g.world.tick,
                g.world.tick as f64 / 1440.0,
                g.world.units.len(),
                tick.all(),
                tick.parts[0],
                tick.parts[1],
                tick.parts[2],
                if waits.is_empty() { String::new() } else { format!(" waited for {}", waits.join("; ")) }
            );
        }
        clock += tick.all();
        ticks.push(tick);
        most_units = most_units.max(g.world.units.len());
        if g.world.tick.is_multiple_of(24) {
            winner = g.winner();
            if winner.is_some() {
                break;
            }
        }
    }
    let out = autorts_bot::matches::outcome(&g, winner);
    let how = if reckon > 0 { format!("reckoned with {reckon} helpers, {slower} times slower, at speed {pace}") } else { format!("helpers {helpers} speed {speed}") };
    println!(
        "{} | {how} | {:.1} min, winner {:?}, state {:016x} | most units at once {most_units} | {:.0} s real",
        setup.to_line(),
        out.minutes(),
        out.winner,
        out.hash,
        began.elapsed().as_secs_f64()
    );
    let line = |name: &str, times: &[f64]| {
        let over = |ms: f64| times.iter().filter(|&&t| t > ms).count();
        println!(
            "  {name}: over 10 ms {} | over 20 ms {} | over 42 ms {} | over 100 ms {} | longest {:.1} ms | all of it {:.1} s",
            over(10.0),
            over(20.0),
            over(42.0),
            over(100.0),
            times.iter().copied().fold(0.0, f64::max),
            times.iter().sum::<f64>() / 1000.0
        );
    };
    line(&format!("{} ticks", ticks.len()), &ticks.iter().map(Tick::all).collect::<Vec<_>>());
    line("  bot 1's turns", &ticks.iter().map(|t| t.parts[0]).collect::<Vec<_>>());
    line("  bot 2's turns", &ticks.iter().map(|t| t.parts[1]).collect::<Vec<_>>());
    line("  of them waiting", &ticks.iter().map(Tick::waiting).collect::<Vec<_>>());
    line("  of them thinking", &ticks.iter().map(Tick::thinking).collect::<Vec<_>>());
    line("  the game's own step", &ticks.iter().map(|t| t.parts[2]).collect::<Vec<_>>());
    for over in [42.0, 20.0] {
        let mut why: BTreeMap<String, usize> = BTreeMap::new();
        for t in ticks.iter().filter(|t| t.all() > over) {
            *why.entry(t.mostly()).or_default() += 1;
        }
        if !why.is_empty() {
            println!("  over {over} ms, by what most of it was: {}", why.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(" | "));
        }
    }
    let (n, waited, waiting) = fight::waits();
    println!("  asked about ahead of time: {n}{}", if reckon > 0 { String::new() } else { format!(", of which the game waited for {waited} ({:.1} ms in all)", waiting.as_secs_f64() * 1000.0) });
    for (what, (n, units, most, took, longest, waits, waited)) in &questions {
        println!("    {what}: {n} | units {:.0} on average, {most} at most | took {:.1} ms on average, {longest:.1} at most, {:.1} s in all | waited for {waits}, {waited:.1} ms", *units as f64 / *n as f64, took / *n as f64, took / 1000.0);
    }
}
