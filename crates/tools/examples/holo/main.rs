//! Trying out the creatures of the card-only mode (design/holo-mode.md) before the mode is
//! built: each set as a team the bot can play, with every card there from the start.
//!
//!     cargo run --release -p autorts-tools --example holo -- check FILE...
//!         what the game's own checks say of a team, and each creature's price by the points rules
//!     ... -- duels FILE [FILE]
//!         every creature against every one of the other set's (or its own), the same money each,
//!         on open ground. 50 is even: what the row's side kept, of all that both kept
//!     ... -- mixes FILE FILE id*3,id*2 id*4,id*1
//!         one mix of creatures against another, by shares of the money
//!     ... -- matches FILE FILE [--n 28] [--minutes 14] [--seed 1] [--threads 8]
//!         whole matches of the newest bot, sides taken in turn over the seven maps
//!
//! `--set id.field=value` changes a unit or building in whichever file has it, before anything
//! is played; `--apart 16` and `--seconds 75` are how a fight starts and how long it may take
//! (`--set raptor.health=120`, `--set raptor.attack.0.damage=12`), and
//! `--without id` takes a unit out of what's trained. `--later beast_den=6,stag=2` has a building
//! or a creature come only at that minute of a match, as its card would, and both bots plan
//! afresh then. `--deals FILE FILE` has each pair of matches go by a line of each file, a deck
//! dealt to each team (`cards.py --deal`, beside this). FILE is a name here (`beetles`) or a path.

use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use autorts_bot::fight::{Side, SimUnit, predict};
use autorts_bot::matches::{MapChoice, Setup, step};
use autorts_bot::planner::worth;
use autorts_sim::check::check_faction;
use autorts_sim::data::{Ability, Faction, RULES_TOML, Rules};
use autorts_sim::game::{Game, MAPS};
use autorts_sim::points::{Kind, Levers, report};
use autorts_sim::terrain::{Pos, SUB, TILE};
use autorts_sim::world::TICKS_PER_SECOND;
use toml::Value;

const SEC: u64 = TICKS_PER_SECOND as u64;
/// What each side of an even fight is worth.
const SIZES: [f64; 3] = [900.0, 1800.0, 3000.0];

struct Args {
    rest: Vec<String>,
    sets: Vec<(String, String)>,
    without: Vec<String>,
    n: usize,
    minutes: u32,
    seed: u64,
    threads: usize,
    apart: i32,
    seconds: u32,
    /// What isn't there till some minute: a building no worker can build, a creature nothing trains.
    later: Vec<(String, u64)>,
    /// The same for each pair of matches by itself: each team's decks dealt (`cards.py --deal`).
    deals: Option<[Vec<Later>; 2]>,
}

type Later = Vec<(String, u64)>;

fn later(text: &str) -> Later {
    text.trim().split(',').map(|p| p.split_once('=').map(|(id, m)| (id.to_string(), m.parse().unwrap())).expect("id=minutes,...")).collect()
}

fn args() -> Args {
    let mut a = Args { rest: vec![], sets: vec![], without: vec![], n: 28, minutes: 14, seed: 1, threads: 8, apart: 16, seconds: 75, later: vec![], deals: None };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        let mut next = || it.next().unwrap_or_else(|| panic!("{x} wants a value"));
        match x.as_str() {
            "--set" => {
                let v = next();
                let (k, v) = v.split_once('=').expect("--set id.field=value");
                a.sets.push((k.into(), v.into()));
            }
            "--without" => a.without.push(next()),
            "--later" => a.later.extend(later(&next())),
            "--deals" => {
                let files = [next(), next()];
                a.deals = Some(files.map(|f| std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{f}: {e}")).lines().map(later).collect()));
            }
            "--n" => a.n = next().parse().unwrap(),
            "--minutes" => a.minutes = next().parse().unwrap(),
            "--seed" => a.seed = next().parse().unwrap(),
            "--threads" => a.threads = next().parse().unwrap(),
            "--apart" => a.apart = next().parse().unwrap(),
            "--seconds" => a.seconds = next().parse().unwrap(),
            _ => a.rest.push(x),
        }
    }
    a
}

/// A set's team, with what the command line changes. (`used` takes in the changes that found
/// something, so that one that found nothing isn't passed over in silence.)
fn load(name: &str, a: &Args, used: &mut HashSet<String>) -> Faction {
    let path = if name.ends_with(".toml") { name.to_string() } else { format!("{}/examples/holo/{name}.toml", env!("CARGO_MANIFEST_DIR")) };
    let mut v: Value = toml::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap_or_else(|e| panic!("{path}: {e}"));
    for (k, x) in &a.sets {
        let (id, field) = k.split_once('.').expect("--set id.field=value");
        for list in ["unit", "building"] {
            let Some(item) = v.get_mut(list).and_then(Value::as_array_mut).and_then(|l| l.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(id))) else { continue };
            let new = toml::from_str::<Value>(&format!("x = {x}")).unwrap_or_else(|e| panic!("{x}: {e}")).get("x").cloned().unwrap();
            let parts: Vec<&str> = field.split('.').collect();
            let mut at = item;
            for p in &parts[..parts.len() - 1] {
                at = match p.parse::<usize>() {
                    Ok(i) => at.get_mut(i).unwrap_or_else(|| panic!("{k}: no number {i}")),
                    Err(_) => at.as_table_mut().unwrap().entry(p.to_string()).or_insert(Value::Table(Default::default())),
                };
            }
            at.as_table_mut().unwrap().insert(parts[parts.len() - 1].into(), new);
            used.insert(k.clone());
        }
    }
    let mut f = autorts_sim::teams::filled(&toml::to_string(&v).unwrap()).unwrap_or_else(|e| panic!("{path}: {e}"));
    for id in &a.without {
        for b in &mut f.buildings {
            if b.trains.contains(id) {
                b.trains.retain(|t| t != id);
                used.insert(id.clone());
            }
        }
    }
    f
}

fn load_all(names: &[String], a: &Args) -> Vec<Faction> {
    let mut used = HashSet::new();
    let out = names.iter().map(|n| load(n, a, &mut used)).collect();
    for k in a.sets.iter().map(|s| &s.0).chain(&a.without) {
        assert!(used.contains(k), "{k}: nothing has it");
    }
    out
}

/// A set's creatures: what's trained and fights.
fn creatures(f: &Faction) -> Vec<String> {
    let trained: HashSet<&String> = f.buildings.iter().flat_map(|b| &b.trains).collect();
    f.units.iter().filter(|u| trained.contains(&u.id) && !u.abilities.iter().any(|a| matches!(a, Ability::Gather { .. }))).map(|u| u.id.clone()).collect()
}

fn has(f: &Faction, id: &String) -> bool {
    f.building(id).is_some() || creatures(f).contains(id)
}

/// Work shared out over threads, and what came of it in order.
fn spread<T: Sync, R: Send>(threads: usize, jobs: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|s| {
        for _ in 0..threads.min(jobs.len()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(i) else { break };
                    let r = work(job);
                    done.lock().unwrap().insert(i, r);
                }
            });
        }
    });
    done.into_inner().unwrap().into_values().collect()
}

fn mean(v: &[f64]) -> (f64, f64) {
    let n = v.len().max(1) as f64;
    let m = v.iter().sum::<f64>() / n;
    let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0).max(1.0)).sqrt();
    (m, sd / n.sqrt())
}

/// An army of so much money, by shares, its first kind in front, facing `dir` from `x` tiles.
/// (`turn` moves everyone about a little, for another go at the same fight.)
fn army(g: &Game, owner: u8, mix: &[(String, f64)], money: f64, x: i32, dir: i32, turn: i32) -> Side {
    let f = g.players[owner as usize - 1].faction;
    let all: f64 = mix.iter().map(|m| m.1).sum();
    let mut s = Side::default();
    let mut back = 0;
    for (id, share) in mix {
        let kind = g.unit_kind_index(f, id).unwrap_or_else(|| panic!("no {id}"));
        let n = (money * share / all / worth(g, kind) as f64).round().max(1.0) as i32;
        let apart = 2 * g.world.kinds[kind].radius + 3 * SUB;
        let rows = (20 * TILE / apart).clamp(4, 12);
        for i in 0..n {
            let (col, row) = (i / rows, i % rows);
            let in_col = (n - col * rows).min(rows);
            let wobble = ((i * 7 + turn * 13) % 5 - 2) * SUB;
            let pos = Pos::new(x * TILE - dir * (back + col * apart), 24 * TILE + (2 * row - in_col + 1) * apart / 2 + wobble);
            s.units.push(SimUnit { kind, pos, hp: g.max_hp(kind) });
        }
        back += ((n - 1) / rows + 1) * apart + 4 * SUB;
    }
    s
}

/// The open ground fights are tried on, with the two teams as either player: [0] has the first
/// as player 1, [1] as player 2.
fn fields(list: &[Faction]) -> [Game; 2] {
    let of = |x: &Faction, y: &Faction| Game::on_map_with(MAPS[0].1, MAPS[0].2, vec![x.clone(), y.clone()], &[0, 1]).unwrap();
    let (x, y) = (&list[0], list.last().unwrap());
    [of(x, y), of(y, x)]
}

/// How the same money of two mixes comes out, of 100: what the first kept, of all that was kept.
/// Over three sizes, as either player, from both ends, twice each.
fn even(g: &[Game; 2], a: &[(String, f64)], b: &[(String, f64)], opts: &Args) -> (f64, f64) {
    let mut out = Vec::new();
    for &money in &SIZES {
        for turn in 0..2 {
            for (k, g) in g.iter().enumerate() {
                let mut ends = 0.0;
                for (x, dir) in [(36 - opts.apart / 2, 1), (36 + opts.apart / 2, -1)] {
                    let (one, two) = if k == 0 { (a, b) } else { (b, a) };
                    let (mine, theirs) = (army(g, 1, one, money, x, dir, turn), army(g, 2, two, money, 72 - x, -dir, turn));
                    let p = predict(g, 1, &mine, &theirs, opts.seconds, true);
                    let (m, t) = ((p.mine - p.mine_lost) as f64 / p.mine.max(1) as f64, (p.theirs - p.theirs_lost) as f64 / p.theirs.max(1) as f64);
                    let kept = if m + t > 0.0 { 100.0 * m / (m + t) } else { 50.0 };
                    ends += if k == 0 { kept } else { 100.0 - kept } / 2.0;
                }
                out.push(ends);
            }
        }
    }
    mean(&out)
}

fn mix(text: &str) -> Vec<(String, f64)> {
    text.split(',').map(|p| p.split_once('*').map_or((p.to_string(), 1.0), |(id, n)| (id.to_string(), n.parse().unwrap()))).collect()
}

/// What one match came to, for each side.
struct Played {
    kept: [f64; 2],
    winner: Option<usize>,
    minutes: f64,
    /// Worth of each kind of creature made.
    made: [BTreeMap<String, f64>; 2],
    /// Worth of what fights, standing at minutes 3, 5, 8 and 11.
    stood: [[f64; 4]; 2],
    /// Worth of what fights made by then, lost or not, and how many workers there were.
    by_then: [[(f64, f64); 4]; 2],
}

/// Takes out of a match what comes later, and gives back where it all was: the building kinds and
/// units whose lists it was in.
fn hold_back(g: &mut Game, team: usize, id: &str) -> Vec<(bool, usize, usize)> {
    let mut was = Vec::new();
    for b in (0..g.building_kinds.len()).filter(|&b| g.building_kinds[b].faction == team && g.building_kinds[b].id == id).collect::<Vec<_>>() {
        for u in 0..g.units.len() {
            if let Some((_, list)) = &mut g.units[u].build
                && let Some(i) = list.iter().position(|&x| x == b)
            {
                list.remove(i);
                was.push((true, u, b));
            }
        }
    }
    for u in (0..g.units.len()).filter(|&u| g.units[u].faction == team && g.world.kinds[u].id == id).collect::<Vec<_>>() {
        for b in 0..g.building_kinds.len() {
            if let Some(i) = g.building_kinds[b].trains.iter().position(|&x| x == u) {
                g.building_kinds[b].trains.remove(i);
                was.push((false, b, u));
            }
        }
    }
    was
}

fn play(teams: &[String; 2], map: usize, seed: u64, late: [Later; 2], a: &Args) -> Played {
    let minutes = a.minutes;
    let mut setup = Setup::own(teams.clone(), ["v5", "v5"], seed, minutes);
    setup.map = MapChoice::Named(MAPS[map].0.into());
    let mut g = setup.game().unwrap_or_else(|e| panic!("{e}"));
    let mut held = Vec::new();
    for (side, late) in late.iter().enumerate() {
        let team = g.players[side].faction;
        held.extend(late.iter().map(|(id, m)| (m * 60 * SEC, side, hold_back(&mut g, team, id))));
    }
    let mut bots = setup.bots_for(&g).unwrap();
    let (limit, mut winner) = (minutes as u64 * 60 * SEC, None);
    let mut seen = HashSet::new();
    let mut made = [BTreeMap::new(), BTreeMap::new()];
    let mut stood = [[0.0; 4]; 2];
    let mut by_then = [[(0.0, 0.0); 4]; 2];
    let fighters = |g: &Game| {
        let mut s = [0.0; 2];
        for u in g.world.units.iter().filter(|u| (1..=2).contains(&u.owner) && g.units[u.kind].gather.is_empty()) {
            s[u.owner as usize - 1] += worth(g, u.kind) as f64;
        }
        s
    };
    while g.world.tick < limit {
        let mut came = [false; 2];
        for (_, side, was) in held.iter().filter(|h| h.0 == g.world.tick) {
            for &(building, at, what) in was {
                if building {
                    g.units[at].build.as_mut().unwrap().1.push(what);
                } else {
                    g.building_kinds[at].trains.push(what);
                }
                came[*side] = true;
            }
        }
        if came != [false; 2] && g.world.tick > 0 {
            // (What it's to build is planned afresh. Its army goes on as it was.)
            let fresh = setup.bots_for(&g).unwrap();
            for (i, mut b) in fresh.into_iter().enumerate().filter(|(i, _)| came[*i]) {
                std::mem::swap(&mut b.tactics, &mut bots[i].tactics);
                std::mem::swap(&mut b.intel, &mut bots[i].intel);
                bots[i] = b;
            }
        } else if came != [false; 2] {
            bots = setup.bots_for(&g).unwrap();
        }
        step(&mut g, &mut bots);
        if g.world.tick.is_multiple_of(SEC) {
            for u in g.world.units.iter().filter(|u| (1..=2).contains(&u.owner) && g.units[u.kind].gather.is_empty()) {
                if seen.insert(u.id) {
                    *made[u.owner as usize - 1].entry(g.world.kinds[u.kind].id.clone()).or_insert(0.0) += worth(&g, u.kind) as f64;
                }
            }
            if let Some(i) = [180, 300, 480, 660].iter().position(|m| g.world.tick == m * SEC) {
                let s = fighters(&g);
                (stood[0][i], stood[1][i]) = (s[0], s[1]);
                for side in 0..2 {
                    let workers = g.world.units.iter().filter(|u| u.owner as usize == side + 1 && !g.units[u.kind].gather.is_empty()).count();
                    by_then[side][i] = (made[side].values().sum(), workers as f64);
                }
            }
            winner = g.winner();
            if winner.is_some() {
                break;
            }
        }
    }
    let s = fighters(&g);
    let kept = match winner {
        Some(w) => [0, 1].map(|i| if w as usize == i + 1 { 100.0 } else { 0.0 }),
        None if s[0] + s[1] > 0.0 => [0, 1].map(|i| 100.0 * s[i] / (s[0] + s[1])),
        None => [50.0; 2],
    };
    Played { kept, winner: winner.map(|w| w as usize - 1), minutes: g.world.tick as f64 / (60 * SEC) as f64, made, stood, by_then }
}

fn matches(list: &[Faction], a: &Args) {
    for (id, _) in &a.later {
        assert!(list.iter().any(|f| has(f, id)), "--later {id}: nothing has it");
    }
    let text: Vec<String> = list.iter().map(Faction::to_toml).collect();
    let (first, second) = (text[0].clone(), text.last().unwrap().clone());
    let jobs: Vec<usize> = (0..a.n).collect();
    let start = Instant::now();
    // The first team is player 1 in every other match, and each map comes round twice running.
    let out = spread(a.threads, &jobs, |&i| {
        let swapped = i % 2 == 1;
        let teams = if swapped { [second.clone(), first.clone()] } else { [first.clone(), second.clone()] };
        let late = |team: usize| {
            let mut l: Later = a.later.iter().filter(|(id, _)| has(&list[team.min(list.len() - 1)], id)).cloned().collect();
            if let Some(d) = &a.deals {
                l.extend(d[team][i / 2 % d[team].len()].iter().cloned());
            }
            l
        };
        let late = if swapped { [late(1), late(0)] } else { [late(0), late(1)] };
        let p = play(&teams, i / 2 % MAPS.len(), a.seed + i as u64 / 2, late, a);
        (swapped, p)
    });
    let side = |swapped: bool, team: usize| if swapped { 1 - team } else { team };
    // (The error's over pairs, the two matches of one having map and seed alike.)
    let kept: Vec<f64> = out.chunks(2).map(|c| c.iter().map(|(s, p)| p.kept[side(*s, 0)]).sum::<f64>() / c.len() as f64).collect();
    let (m, e) = mean(&kept);
    let won = |team: usize| out.iter().filter(|(s, p)| p.winner == Some(side(*s, team))).count();
    let over: Vec<f64> = out.iter().filter(|(_, p)| p.winner.is_some()).map(|(_, p)| p.minutes).collect();
    println!("first team kept {m:.0} of 100, give or take {e:.0}; won {}, lost {}, not over at {} minutes {}; those over took {:.1} minutes", won(0), won(1), a.minutes, out.len() - over.len(), mean(&over).0);
    for team in 0..2 {
        let stood: Vec<String> = (0..4).map(|k| format!("{:.0}", mean(&out.iter().map(|(s, p)| p.stood[side(*s, team)][k]).collect::<Vec<_>>()).0)).collect();
        // (Of the matches still going by then.)
        let of = |k: usize, f: fn(&(f64, f64)) -> f64| mean(&out.iter().filter(|(_, p)| p.minutes >= [3.0, 5.0, 8.0, 11.0][k]).map(|(s, p)| f(&p.by_then[side(*s, team)][k])).collect::<Vec<_>>()).0;
        let by_then: Vec<String> = (0..3).map(|k| format!("{:.0} ({:.0} workers)", of(k, |b| b.0), of(k, |b| b.1))).collect();
        let mut made: BTreeMap<&str, f64> = BTreeMap::new();
        for (s, p) in &out {
            for (k, v) in &p.made[side(*s, team)] {
                *made.entry(k).or_default() += v;
            }
        }
        let all: f64 = made.values().sum();
        let mut made: Vec<_> = made.into_iter().collect();
        made.sort_by(|a, b| b.1.total_cmp(&a.1));
        let made: Vec<String> = made.iter().map(|(k, v)| format!("{k} {:.0}%", 100.0 * v / all)).collect();
        println!("  {}: army at 3, 5, 8, 11 minutes {}; made {}", list[team.min(list.len() - 1)].faction.name, stood.join(", "), made.join(", "));
        println!("    made by 3, 5, 8 minutes, lost or not: {}", by_then.join(", "));
    }
    println!("  ({} matches in {:.0} s)", out.len(), start.elapsed().as_secs_f64());
}

fn main() {
    let a = args();
    let (what, rest) = a.rest.split_first().expect("check, duels, mixes or matches");
    match what.as_str() {
        "check" => {
            let (levers, rules) = (Levers::standard(), Rules::parse(RULES_TOML).unwrap());
            for f in load_all(rest, &a) {
                for p in check_faction(&f, &rules) {
                    println!("{}: {p}", f.faction.name);
                }
                let rep = report(&levers, &f, &rules);
                for id in creatures(&f) {
                    let u = f.unit(&id).unwrap();
                    let it = rep.item(Kind::Unit, &id).unwrap();
                    println!("  {id}: costs {} and {}, {it:?}", u.cost.matter, u.cost.energy);
                }
            }
        }
        "duels" => {
            let list = load_all(rest, &a);
            let (rows, cols) = (creatures(&list[0]), creatures(list.last().unwrap()));
            let g = fields(&list);
            let jobs: Vec<(usize, usize)> = (0..rows.len()).flat_map(|r| (0..cols.len()).map(move |c| (r, c))).collect();
            let out = spread(a.threads, &jobs, |&(r, c)| even(&g, &[(rows[r].clone(), 1.0)], &[(cols[c].clone(), 1.0)], &a).0);
            println!("{:>11} {}", "", cols.iter().map(|c| format!("{c:>10}")).collect::<String>());
            for (r, row) in rows.iter().enumerate() {
                println!("{row:>11} {}", (0..cols.len()).map(|c| format!("{:>10.0}", out[r * cols.len() + c])).collect::<String>());
            }
        }
        "mixes" => {
            let g = fields(&load_all(&rest[..rest.len() - 2], &a));
            let (x, y) = (mix(&rest[rest.len() - 2]), mix(&rest[rest.len() - 1]));
            let (m, e) = even(&g, &x, &y, &a);
            println!("{m:.0} of 100, give or take {e:.0}");
        }
        "matches" => matches(&load_all(rest, &a), &a),
        _ => panic!("check, duels, mixes or matches"),
    }
}
