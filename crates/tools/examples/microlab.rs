//! Even fights between drafted armies, with one bot's small decisions (who shoots what, who
//! steps back, which spells) on one side and another's on the other: what a change to them
//! is worth, in minutes, where whole matches would take hours to show it.
//!
//!     microlab [--bots v5x,v5] [--decks 200] [--seed 1] [--worth 2000] [--mix real]
//!              [--cross] [--strung TILES] [--only ABILITY] [--casts] [--team FILE[,FILE]]
//!
//! Each deck is drafted by chance. An army is some of its cards, to `--worth` resources:
//! `--mix real` has rares, uncommons and commons in the shares bots' armies had in whole
//! matches, `--mix rich` a third of each. Both sides have the same army, one the image of
//! the other turned half way round (`--cross`: each side one of a deck of its own), and each
//! fight is had twice, the bots exchanging sides. `--strung` has the armies come strung out
//! over so many tiles. `--only Lockdown` plays only the armies with that ability, and
//! `--casts` says what was cast. With `--team` the armies are some of the fighters a team can
//! train (a team's file, `terran` or `zerg`) in place of a deck's cards; with two of them, each
//! side has one of its own, and each bot plays both.
//!
//! A side's score is 50, and half of what share of its army it has left less what the other
//! has: 50 is even, and 100 is everything for nothing. The error's worked out over the decks.
//! The field's flat and open, and both sides are told to attack: there's no high ground in
//! it, no way in to hold and nobody running, so a gain here still has to be shown in whole
//! matches (`tools drafts`).

use std::collections::BTreeMap;
use std::fs::File;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use autorts_bot::intel::{Intel, fights};
use autorts_bot::planner::worth;
use autorts_bot::tactics::Tactics;
use autorts_sim::cards::{self, Deck, Rarity};
use autorts_sim::combat_events::CombatEvent;
use autorts_sim::data::{Faction, RULES_TOML, Rules};
use autorts_sim::fights::FieldLike;
use autorts_sim::game::{Game, MapResources};
use autorts_sim::map::Map;
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{Pos, SUB, TILE};
use autorts_sim::test_factions::TestFaction;
use autorts_sim::world::TICKS_PER_SECOND;

/// One of the machine's places to run on, held till it's dropped: the same ones `tools
/// drafts` takes turns for.
struct Turn(#[allow(dead_code)] File);

impl Turn {
    fn take(places: usize) -> Turn {
        let dir = std::env::temp_dir().join("autorts-turns");
        std::fs::create_dir_all(&dir).expect("a folder for the locks");
        loop {
            for i in 0..places {
                if let Ok(f) = File::create(dir.join(format!("{i}.lock")))
                    && f.try_lock().is_ok()
                {
                    return Turn(f);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

struct Args {
    bots: [String; 2],
    decks: usize,
    seed: u64,
    worth: u32,
    mix: String,
    cross: bool,
    strung: u64,
    only: String,
    casts: bool,
    teams: Vec<String>,
}

/// A unit of an army: its kind, where it starts from the army's middle (facing east), and
/// its mana in thousandths of the most it can have.
type Soldier = (usize, Pos, i64);

/// An army of some of a deck's cards: each kind and how many, the front row first.
fn army(g: &Game, kinds: &[(usize, Rarity)], a: &Args, rng: &mut Rng) -> Vec<(usize, u32)> {
    let shares = match a.mix.as_str() {
        "commons" => [1.0, 0.0, 0.0],
        "rich" => [0.34, 0.33, 0.33],
        // (The bot's armies on 2026-12-22: 56% commons, 31% uncommons and 13% rares.)
        _ => [0.55, 0.3, 0.15],
    };
    let mut out = Vec::new();
    for ((rarity, n), share) in [(Rarity::Common, 2), (Rarity::Uncommon, 2), (Rarity::Rare, 1)].into_iter().zip(shares) {
        let mut of: Vec<usize> = kinds.iter().filter(|k| k.1 == rarity).map(|k| k.0).collect();
        let n = n.min(of.len());
        for i in 0..n {
            let kind = of.remove(rng.below(of.len() as u64) as usize);
            let many = a.worth as f64 * share / n as f64 / worth(g, kind) as f64;
            // (A share too small for one of the kind buys one now and then.)
            let by_chance = many < 0.5 && i == 0 && (rng.below(1000) as f64) < many * 1000.0;
            let many = if by_chance { 1 } else { many.round() as u32 };
            if many > 0 {
                out.push((kind, many));
            }
        }
    }
    out.sort_by_key(|&(k, _)| (g.combat_kinds[k].attacks.iter().map(|a| a.range).max().unwrap_or(0), k));
    out
}

/// An army of some of the fighters a team can train, each a share of its own of what it's worth.
fn army_of_a_team(g: &Game, faction: usize, a: &Args, rng: &mut Rng) -> Vec<(usize, u32)> {
    let trained = |k: usize| g.building_kinds.iter().any(|b| b.faction == faction && b.trains.contains(&k));
    let all = (0..g.units.len()).filter(|&k| g.units[k].gather.is_empty() && trained(k) && fights(g, k));
    let shares: Vec<(usize, u64)> = all.map(|k| (k, rng.below(100))).filter(|s| s.1 >= 30).collect();
    let whole = shares.iter().map(|s| s.1).sum::<u64>().max(1) as f64;
    let mut out: Vec<(usize, u32)> = shares.iter().map(|&(k, s)| (k, (a.worth as f64 * s as f64 / whole / worth(g, k) as f64).round() as u32)).filter(|x| x.1 > 0).collect();
    out.sort_by_key(|&(k, _)| (g.combat_kinds[k].attacks.iter().map(|a| a.range).max().unwrap_or(0), k));
    out
}

/// A team by its file, or by a test faction's name.
fn team(spec: &str) -> Faction {
    match TestFaction::from_name(spec) {
        Some(f) => f.load(),
        None => Faction::parse(&std::fs::read_to_string(spec).expect("a team's file")).expect("a team"),
    }
}

/// The army drawn up in rows.
fn drawn_up(g: &Game, army: &[(usize, u32)], strung: u64, rng: &mut Rng) -> Vec<Soldier> {
    let mut out = Vec::new();
    let mut back = 0i32;
    for &(k, n) in army {
        let step = 2 * g.world.kinds[k].radius + 2 * SUB;
        let rows = ((14 * TILE) / step).clamp(1, n as i32);
        let columns = (n as i32 + rows - 1) / rows;
        for i in 0..n as i32 {
            let (c, r) = (i / rows, i % rows);
            let in_column = if c == columns - 1 { n as i32 - c * rows } else { rows };
            let mut aside = || rng.below(6 * SUB as u64) as i32 - 3 * SUB;
            let at = Pos::new(back - c * step - step / 2 + aside(), (2 * r - in_column + 1) * step / 2 + aside());
            let late = if strung > 0 { rng.below(strung * TILE as u64) as i32 } else { 0 };
            out.push((k, Pos::new(at.x - late, at.y), 500 + rng.below(501) as i64));
        }
        back -= columns * step + 2 * SUB;
    }
    for s in &mut out {
        s.1.x -= back / 2;
    }
    out
}

/// How a side did.
#[derive(Default)]
struct Did {
    casts: BTreeMap<String, u32>,
    /// How many units had each ability.
    had: BTreeMap<String, u32>,
}

/// Time spent thinking by each bot, in nanoseconds, and over how many ticks.
static SPENT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static TICKS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// One fight: the share each side has left. `ways` is which bot has each side, and `west`
/// which of the two sides starts to the west and is made first.
fn fight(mut g: Game, a: &Args, armies: [&[Soldier]; 2], ways: [usize; 2], west: usize, apart: i32, did: &mut [Did; 2]) -> [f64; 2] {
    g.combat_events.watch();
    let middle = Pos::new(g.world.map.width() as i32 * TILE / 2, g.world.map.height() as i32 * TILE / 2);
    let at = |side: usize, p: Pos| {
        let s = if side == west { 1 } else { -1 };
        Pos::new(middle.x - s * apart / 2 + s * p.x, middle.y + s * p.y)
    };
    let mut brought = [0.0; 2];
    let mut ids = [Vec::new(), Vec::new()];
    for n in 0..armies[0].len().max(armies[1].len()) {
        for side in [west, 1 - west] {
            let Some(&(kind, p, mana)) = armies[side].get(n) else { continue };
            let owner = side as u8 + 1;
            let id = g.spawn_unit(owner, kind, at(side, p));
            g.fighters.get_mut(&id).unwrap().mana = g.max_mana(owner, kind) * mana / 1000;
            brought[side] += worth(&g, kind) as f64;
            ids[side].push(id);
            for ab in &g.combat_kinds[kind].abilities {
                *did[ways[side]].had.entry(kind_of(&ab.rules)).or_default() += 1;
            }
        }
    }
    g.see_now();
    let goals = [at(1, Pos::new(0, 0)), at(0, Pos::new(0, 0))];
    let mut minds: Vec<(Intel, Tactics)> = (0..2)
        .map(|side| {
            g.order_attack_move(&ids[side], goals[side]);
            // (Each has seen the other's army before, as in most matches it has.)
            let mut intel = Intel::new(&g, side as u8 + 1);
            if a.bots[ways[side]] == "v5x" {
                intel.knows_all(&g);
            }
            let mut t = Tactics::new(&g, &intel, side as u64);
            t.alt = a.bots[ways[side]] == "v5x";
            (intel, t)
        })
        .collect();
    let alive = |g: &Game, side: usize| g.world.units.iter().any(|u| u.owner == side as u8 + 1 && fights(g, u.kind));
    let mut t = 0;
    while t < 60 * TICKS_PER_SECOND && alive(&g, 0) && alive(&g, 1) {
        // (The two take turns at deciding first.)
        for n in 0..2 {
            let side = if (t / 6).is_multiple_of(2) { n } else { 1 - n };
            let (intel, tactics) = &mut minds[side];
            let from = Instant::now();
            tactics.skirmish(&mut g, intel, goals[side]);
            SPENT[ways[side]].fetch_add(from.elapsed().as_nanos() as u64, Relaxed);
            TICKS[ways[side]].fetch_add(1, Relaxed);
        }
        g.step();
        t += 1;
        for (tick, e) in g.combat_events.recent() {
            if let CombatEvent::Cast { caster, kind, ability, .. } = e
                && *tick + 1 == g.world.tick
                && let Some(u) = g.world.unit(*caster)
            {
                *did[ways[u.owner as usize - 1]].casts.entry(kind_of(&g.combat_kinds[*kind].abilities[*ability].rules)).or_default() += 1;
            }
        }
    }
    [0, 1].map(|side| {
        let own = g.world.units.iter().filter(|u| u.owner == side as u8 + 1);
        own.map(|u| worth(&g, u.kind) as f64 * g.fighter(u.id).map_or(0, |f| f.hp.max(0)) as f64 / g.max_hp(u.kind) as f64).sum::<f64>() / brought[side]
    })
}

/// An ability's kind, by its rules' name.
fn kind_of(rules: &autorts_sim::combat::AbilityRules) -> String {
    let what = format!("{rules:?}");
    what.split([' ', '(', '{']).next().unwrap_or("").to_string()
}

/// A deck's fights: the first bot's score, and the share of them it won.
fn deck(n: usize, a: &Args, did: &mut [Did; 2]) -> Option<(f64, f64)> {
    let s = (a.seed << 24) + n as u64 * 2;
    let decks = [s, if a.cross { s + 1 } else { s }].map(|s| Deck::drafted_on(0, s));
    let map = Map::parse(&vec!["...."; 4].join("\n")).unwrap();
    let factions = match &a.teams[..] {
        [] => decks.iter().map(|d| cards::faction(d).expect("a deck's faction")).collect(),
        teams => [&teams[0], &teams[teams.len() - 1]].map(|t| team(t)).into(),
    };
    let (teams, cross) = (!a.teams.is_empty(), a.cross || a.teams.len() > 1);
    let base = Game::new(map, MapResources { matter_per_patch: 0, energy_per_node: 0 }, Rules::parse(RULES_TOML).unwrap(), factions, &[0, 1]);
    let kinds = |i: usize| -> Vec<(usize, Rarity)> { decks[i].units().filter_map(|c| Some((base.unit_kind_index(i, &c.id())?, c.rarity))).collect() };
    let has = |k: usize| a.only.is_empty() || base.combat_kinds[k].abilities.iter().any(|ab| kind_of(&ab.rules) == a.only);
    let mut rng = Rng::new(s ^ 0x51ab);
    let (mut score, mut won, mut n) = (0.0, 0.0, 0.0);
    for _ in 0..2 {
        let of = |i: usize, rng: &mut Rng| if teams { army_of_a_team(&base, i, a, rng) } else { army(&base, &kinds(i), a, rng) };
        let first = of(0, &mut rng);
        let ours = drawn_up(&base, &first, a.strung, &mut rng);
        let theirs = if cross {
            let second = of(1, &mut rng);
            drawn_up(&base, &second, a.strung, &mut rng)
        } else {
            ours.iter().map(|&(k, p, m)| (base.unit_kind_index(1, &base.world.kinds[k].id).unwrap(), p, m)).collect()
        };
        let apart = (14 + rng.below(6) as i32) * TILE;
        let (west, tick) = (rng.below(2) as usize, rng.below(100_000) / 6 * 6);
        if ours.is_empty() || theirs.is_empty() || !first.iter().any(|f| has(f.0)) {
            continue;
        }
        for ways in [[0, 1], [1, 0]] {
            let mut field = FieldLike::of(&base).make(72, 48);
            field.world.tick = tick;
            let left = fight(field, a, [&ours, &theirs], ways, west, apart, did);
            let (mine, other) = (left[ways[0]], left[ways[1]]);
            score += 50.0 + 50.0 * (mine - other);
            won += if mine == other { 50.0 } else { (mine > other) as u32 as f64 * 100.0 };
            n += 1.0;
        }
    }
    (n > 0.0).then(|| (score / n, won / n))
}

fn main() -> ExitCode {
    let mut a = Args { bots: ["v5x".into(), "v5".into()], decks: 200, seed: 1, worth: 2000, mix: "real".into(), cross: false, strung: 0, only: String::new(), casts: false, teams: Vec::new() };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut value = || it.next().unwrap_or_default();
        match k.as_str() {
            "--bots" => a.bots = value().split_once(',').map(|(x, y)| [x.to_string(), y.to_string()]).unwrap_or_default(),
            "--decks" => a.decks = value().parse().unwrap_or(a.decks),
            "--seed" => a.seed = value().parse().unwrap_or(a.seed),
            "--worth" => a.worth = value().parse().unwrap_or(a.worth),
            "--mix" => a.mix = value(),
            "--cross" => a.cross = true,
            "--strung" => a.strung = value().parse().unwrap_or(0),
            "--only" => a.only = value(),
            "--casts" => a.casts = true,
            "--team" => a.teams = value().split(',').map(String::from).collect(),
            _ => a.bots = Default::default(),
        }
    }
    if a.bots.iter().any(|b| !["v5", "v5x"].contains(&b.as_str())) || !["real", "rich", "commons"].contains(&a.mix.as_str()) {
        eprintln!("usage: microlab [--bots v5x,v5] [--decks N] [--seed N] [--worth N] [--mix real|rich|commons] [--cross] [--strung TILES] [--only ABILITY] [--casts] [--team FILE[,FILE]]");
        return ExitCode::FAILURE;
    }
    let places = std::thread::available_parallelism().map_or(8, |n| n.get()).saturating_sub(4).max(1);
    let next = AtomicUsize::new(0);
    let done: Mutex<(BTreeMap<usize, (f64, f64)>, [Did; 2])> = Mutex::new(Default::default());
    std::thread::scope(|scope| {
        for _ in 0..places.min(a.decks) {
            scope.spawn(|| {
                let _turn = Turn::take(places);
                loop {
                    let n = next.fetch_add(1, Relaxed);
                    if n >= a.decks {
                        break;
                    }
                    let mut did: [Did; 2] = Default::default();
                    let Some(score) = deck(n, &a, &mut did) else { continue };
                    let mut done = done.lock().unwrap();
                    done.0.insert(n, score);
                    for (sum, d) in done.1.iter_mut().zip(did) {
                        for (k, n) in d.casts {
                            *sum.casts.entry(k).or_default() += n;
                        }
                        for (k, n) in d.had {
                            *sum.had.entry(k).or_default() += n;
                        }
                    }
                }
            });
        }
    });
    let (scores, did) = done.into_inner().unwrap();
    let stat = |v: Vec<f64>| {
        let n = v.len().max(1) as f64;
        let mean = v.iter().sum::<f64>() / n;
        (mean, (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0) / n).sqrt())
    };
    let (score, error) = stat(scores.values().map(|s| s.0).collect());
    let (won, won_error) = stat(scores.values().map(|s| s.1).collect());
    println!("{} against {}: scores {score:.2} (+-{error:.2}) and wins {won:.1}% (+-{won_error:.1}), over {} decks", a.bots[0], a.bots[1], scores.len());
    for i in 0..2 {
        let us = SPENT[i].load(Relaxed) as f64 / 1000.0 / TICKS[i].load(Relaxed).max(1) as f64;
        println!("{}: {us:.1} millionths of a second's thinking a tick", a.bots[i]);
        if a.casts {
            let each = did[i].had.iter().filter_map(|(k, n)| Some(format!("{k} {:.2}", *did[i].casts.get(k)? as f64 / *n as f64)));
            println!("  casts for each unit with the ability: {}", each.collect::<Vec<_>>().join("  "));
        }
    }
    ExitCode::SUCCESS
}
