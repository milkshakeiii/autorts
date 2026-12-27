//! What's being tried out (bot v5x: `alt`), against the bot without it, from the same moments of
//! real matches: each match is copied every three quarters of a minute, and played on from there
//! for a while twice, with one side's bot v5x and then v5. What that side's units and buildings
//! are worth beside the other's at the end is the difference it made.
//!
//!     moments TEAM [TEAM] [--games N] [--minutes N] [--for SECONDS] [--seed N]
//!
//! A whole match says who won and no more, so it takes some hundreds of them to see what a
//! hundred moments show. But it only sees what comes of a choice while it's played on for: what's
//! kept for whole matches should be tried in whole matches too (`tools league`). TEAM is a
//! faction file or a test faction's name; the first is the side that tries things out.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use autorts_bot::Bot;
use autorts_bot::matches::{MapChoice, Setup, Team, step};
use autorts_bot::planner::worth;
use autorts_sim::game::Game;
use autorts_sim::test_factions::TestFaction;
use autorts_sim::world::TICKS_PER_SECOND;

const SECOND: u64 = TICKS_PER_SECOND as u64;
/// How often a match is copied, and from when, in seconds: once there are armies.
const EVERY: u64 = 45;
const FROM: u64 = 160;

/// What a side's units and buildings are worth, each by the health it has left.
fn has(g: &Game, player: u8) -> f64 {
    let units = g.world.units.iter().filter(|u| u.owner == player).map(|u| worth(g, u.kind) as f64 * g.fighter(u.id).map_or(0, |f| f.hp.max(0)) as f64 / g.max_hp(u.kind).max(1) as f64);
    let buildings = g.buildings.iter().filter(|b| b.owner == player).map(|b| {
        let k = &g.building_kinds[b.kind];
        (k.cost.matter + k.cost.energy) as f64 * b.hp as f64 / k.hp.max(1) as f64
    });
    units.sum::<f64>() + buildings.sum::<f64>()
}

fn main() {
    let mut teams: Vec<Team> = Vec::new();
    let (mut games, mut minutes, mut seconds, mut seed) = (28, 6, 40, 1);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut number = || args.next().and_then(|v| v.parse::<u64>().ok()).expect("a number");
        match a.as_str() {
            "--games" => games = number(),
            "--minutes" => minutes = number(),
            "--for" => seconds = number(),
            "--seed" => seed = number(),
            name => teams.push(match TestFaction::from_name(name) {
                Some(f) => Team::Test(f),
                None => Team::Own(std::fs::read_to_string(name).unwrap_or_else(|e| panic!("can't read {name}: {e}"))),
            }),
        }
    }
    let (Some(first), Some(second)) = (teams.first(), teams.last()) else {
        eprintln!("usage: moments TEAM [TEAM] [--games N] [--minutes N] [--for SECONDS] [--seed N]");
        return;
    };
    let next = AtomicUsize::new(0);
    let made: Mutex<Vec<f64>> = Mutex::new(Vec::new());
    let play = |n: u64| {
        // (Each of the starts in turn.)
        let me = 1 + (n % 2) as u8;
        let (mut teams, mut bots) = ([first.clone(), second.clone()], ["v5x".to_string(), "v5".to_string()]);
        if me == 2 {
            teams.reverse();
            bots.reverse();
        }
        let (mut g, mut bots) = Setup { teams, bots, seed: seed + n, max_minutes: 60, map: MapChoice::default() }.start().unwrap();
        while g.world.tick < minutes * 60 * SECOND && g.winner().is_none() {
            // (Not all of them at the same second of the match.)
            if g.world.tick >= FROM * SECOND && g.world.tick % (EVERY * SECOND) == (n * 7 % EVERY) * SECOND {
                let [with, without] = [true, false].map(|on| {
                    let (mut g, mut bots): (Game, [Bot; 2]) = (g.clone(), bots.clone());
                    bots[me as usize - 1].try_out(on);
                    let end = g.world.tick + seconds * SECOND;
                    while g.world.tick < end && g.winner().is_none() {
                        step(&mut g, &mut bots);
                    }
                    has(&g, me) - has(&g, 3 - me)
                });
                made.lock().unwrap().push(with - without);
            }
            step(&mut g, &mut bots);
        }
    };
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Relaxed) as u64;
                    if n >= games {
                        break;
                    }
                    play(n);
                }
            });
        }
    });
    let made = made.into_inner().unwrap();
    let n = made.len().max(1) as f64;
    let mean = made.iter().sum::<f64>() / n;
    let error = (made.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n / n).sqrt();
    println!("{} moments, each played on for {seconds} s: {mean:+.1} in resources (+-{error:.1})", made.len());
    println!("  no different in {}, better in {}, worse in {}", made.iter().filter(|x| **x == 0.0).count(), made.iter().filter(|x| **x > 0.0).count(), made.iter().filter(|x| **x < 0.0).count());
}
