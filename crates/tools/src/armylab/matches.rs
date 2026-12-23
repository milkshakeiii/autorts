//! What the lab takes from whole matches: its situations, and how a plan becomes an army.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use autorts_bot::matches::step;
use autorts_bot::planner::{Means, made_from, worth};
use autorts_sim::game::Game;
use autorts_sim::world::TICKS_PER_SECOND;

use super::field::{Field, Mix};
use super::search::{Effort, Tries, all_up, apart, blend, by_worth, chosen, composer, search, whole};
use super::{Args, Situation, each, read_names, say_names, says_mix, shown, stat};
use crate::drafts::{Turn, pair, setup_of};

const SEC: u64 = TICKS_PER_SECOND as u64;

/// Matches played so many at once, taking turns with whatever else is played on this machine.
fn played<R: Send>(threads: usize, jobs: &[(u64, usize)], work: impl Fn(u64, usize) -> R + Sync) -> Vec<R> {
    let places = std::thread::available_parallelism().map_or(8, |n| n.get()).saturating_sub(4).max(1);
    let next = AtomicUsize::new(0);
    let done: Mutex<BTreeMap<usize, R>> = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(places).min(jobs.len()) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(seed, p)) = jobs.get(i) else { break };
                    let _turn = Turn::take(places);
                    let r = work(seed, p);
                    done.lock().unwrap().insert(i, r);
                }
            });
        }
    });
    done.into_inner().unwrap().into_values().collect()
}

/// A side's units, workers apart: how many of each kind.
fn army_of(g: &Game, player: u8) -> BTreeMap<usize, f64> {
    let mut m = BTreeMap::new();
    for u in g.world.units.iter().filter(|u| u.owner == player && g.units[u.kind].gather.is_empty()) {
        *m.entry(u.kind).or_default() += 1.0;
    }
    m
}

/// Situations out of matches of bot v5 with itself, each side's at each of these minutes, where
/// both had an army to speak of.
pub fn record(threads: usize, seed: u64, pairs: usize, minutes: &[u32]) -> Vec<Situation> {
    let jobs: Vec<(u64, usize)> = (0..pairs).map(|p| (seed, p)).collect();
    let all = played(threads, &jobs, |seed, p| {
        let (decks, map) = pair(p, seed, None, None);
        let (mut g, mut bots) = setup_of(&decks, ["v5", "v5"], map, seed + p as u64, 20).start().expect("a match");
        let mut out = Vec::new();
        for &minute in minutes {
            while g.world.tick < minute as u64 * 60 * SEC && !(g.world.tick.is_multiple_of(SEC) && g.winner().is_some()) {
                step(&mut g, &mut bots);
            }
            if g.world.tick < minute as u64 * 60 * SEC {
                break;
            }
            let named = |m: BTreeMap<usize, f64>| m.into_iter().map(|(k, n)| (g.world.kinds[k].id.clone(), n)).collect::<Vec<_>>();
            let armies = [army_of(&g, 1), army_of(&g, 2)];
            let all = |m: &BTreeMap<usize, f64>| m.iter().map(|(&k, n)| n * worth(&g, k) as f64).sum::<f64>();
            if armies.iter().any(|m| all(m) < 300.0) {
                continue;
            }
            for i in 0..2 {
                let mut known = BTreeMap::new();
                for r in bots[i].intel.roster() {
                    *known.entry(r.kind).or_default() += 1.0;
                }
                let me = i as u8 + 1;
                let mut built: Vec<String> = g.buildings.iter().filter(|b| b.owner == me && b.complete).map(|b| g.building_kinds[b.kind].id.clone()).collect();
                built.sort();
                built.dedup();
                out.push(Situation { seed, pair: p, me, minute, theirs: named(armies[1 - i].clone()), known: named(known), mine: named(armies[i].clone()), built });
            }
        }
        out
    });
    all.into_iter().flatten().collect()
}

/// Why a unit that's below its share of the plan isn't being made.
const WHY: [&str; 6] = ["not unlocked yet", "no free place", "no supply", "short of matter", "short of energy", "nothing: it's next"];

/// Fifteen seconds of one side of a match. Armies are by how many of each kind, what's planned
/// and made by worth.
#[derive(Clone, Debug, Default)]
struct Look {
    seed: u64,
    pair: usize,
    me: u8,
    second: u64,
    plan: Vec<(String, f64)>,
    made: Vec<(String, f64)>,
    /// What's standing: what it had two minutes ago, and what's come since.
    old: Vec<(String, f64)>,
    young: Vec<(String, f64)>,
    known: Vec<(String, f64)>,
    /// What it could make, money and places apart.
    can: Vec<(String, f64)>,
    /// How far below its share each unit of the plan was, by why it wasn't being made
    /// ("kind#why"), summed over the seconds.
    why: Vec<(String, f64)>,
    /// Places to make fighters standing idle, and all there are, summed over the seconds; and
    /// how much of the most supply there can be is used, in hundredths.
    idle: Vec<(String, f64)>,
}

impl Look {
    fn line(&self) -> String {
        let parts = [&self.plan, &self.made, &self.old, &self.young, &self.known, &self.can, &self.why, &self.idle].map(|v| say_names(v));
        format!("{} {} {} {} | {}", self.seed, self.pair, self.me, self.second, parts.join(" | "))
    }

    fn read(line: &str) -> Option<Look> {
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        let [at, plan, made, old, young, known, can, why, idle] = parts[..] else { return None };
        let n: Vec<u64> = at.split(' ').filter_map(|x| x.parse().ok()).collect();
        let [seed, pair, me, second] = n[..] else { return None };
        Some(Look { seed, pair: pair as usize, me: me as u8, second, plan: read_names(plan), made: read_names(made), old: read_names(old), young: read_names(young), known: read_names(known), can: read_names(can), why: read_names(why), idle: read_names(idle) })
    }
}

/// How far below their shares the plan's units are, each with why it isn't being made just now.
fn short(g: &Game, me: u8, plan: &autorts_bot::build::Plan) -> Vec<(usize, usize, f64)> {
    let has = |r: usize| g.buildings.iter().any(|b| b.owner == me && b.complete && g.building_kinds[b.kind].counts_as.contains(&r));
    let supply = |k: usize| (g.count_units(me, k) as u32 * g.units[k].supply2.max(1)) as f64;
    let have = |k: usize| supply(k) + plan.changes.iter().filter(|c| c.0 == k).map(|c| supply(c.1)).sum::<f64>();
    let all: f64 = plan.army.iter().map(|a| have(a.0)).sum::<f64>().max(1.0);
    let shares: f64 = plan.army.iter().map(|a| a.1 as f64).sum::<f64>().max(1.0);
    let p = g.player(me);
    let room = p.supply_cap2.saturating_sub(p.supply_used2);
    let (matter, energy) = g.spendable(me);
    let money = |k: usize| {
        let c = g.units[k].cost;
        if (c.matter as u64) > matter { 3 } else if (c.energy as u64) > energy { 4 } else { 5 }
    };
    let mut out = Vec::new();
    for &(k, share) in &plan.army {
        let below = share as f64 / shares - have(k) / all;
        if below <= 0.02 {
            continue;
        }
        let at: Vec<_> = g.buildings.iter().filter(|b| b.owner == me && b.complete && g.building_kinds[b.kind].trains.contains(&k)).collect();
        let why = if at.is_empty() || !g.units[k].requires.iter().all(|&r| has(r)) {
            0
        } else if !at.iter().any(|b| b.queue.len() + b.active.len() < g.building_kinds[b.kind].slots as usize) {
            1
        } else if g.units[k].supply2 > room {
            2
        } else {
            money(k)
        };
        out.push((k, why, below));
    }
    for &(_, into, share) in &plan.changes {
        let below = share as f64 / shares - supply(into) / all;
        if below > 0.02 {
            out.push((into, if g.units[into].requires.iter().all(|&r| has(r)) { money(into) } else { 0 }, below));
        }
    }
    out
}

/// Matches of bot v5 with itself (or of others: `Args::bots`), every fifteen seconds of them.
/// Kept in a file, as the situations are.
fn looks(a: &Args) -> Vec<Look> {
    // (Which of the two is player 1, where they're not the same.)
    let same = a.bots[0] == a.bots[1];
    let first = |p: usize| if same { 0 } else { p % 2 };
    let of = if a.bots.iter().all(|b| b == "v5") { String::new() } else { format!("-{}-{}", a.bots[0], a.bots[1]) };
    let file = a.dir.join(format!("looks-{}-{}{of}.txt", a.seed, a.pairs));
    let had: Vec<Look> = std::fs::read_to_string(&file).unwrap_or_default().lines().filter_map(Look::read).collect();
    if !had.is_empty() {
        return had;
    }
    let jobs: Vec<(u64, usize)> = (a.seed..a.seed + 4).flat_map(|s| (0..a.pairs).map(move |p| (s, p))).collect();
    let all: Vec<Look> = played(a.threads, &jobs, |seed, p| {
        let (decks, map) = pair(p, seed, None, None);
        let who = [&a.bots[first(p)], &a.bots[1 - first(p)]].map(String::as_str);
        let (mut g, mut bots) = setup_of(&decks, who, map, seed + p as u64, 16).start().expect("a match");
        let mut born: BTreeMap<u32, (u64, usize)> = BTreeMap::new();
        let mut made: [BTreeMap<usize, f64>; 2] = Default::default();
        let mut why: [BTreeMap<(usize, usize), f64>; 2] = Default::default();
        let mut idle = [[0.0; 2]; 2];
        let mut out = Vec::new();
        while g.world.tick < 16 * 60 * SEC {
            step(&mut g, &mut bots);
            if !g.world.tick.is_multiple_of(SEC) {
                continue;
            }
            let s = g.world.tick / SEC;
            if g.winner().is_some() {
                break;
            }
            for u in g.world.units.iter().filter(|u| g.units[u.kind].gather.is_empty()) {
                let of = &mut made[u.owner as usize - 1];
                let was = born.insert(u.id, (born.get(&u.id).map_or(s, |b| b.0), u.kind));
                if was.is_none_or(|w| w.1 != u.kind) {
                    *of.entry(u.kind).or_default() += worth(&g, u.kind) as f64;
                    // (What's become another is that one now, and was made as it.)
                    if let Some((_, from)) = was {
                        *of.entry(from).or_default() -= worth(&g, from) as f64;
                        born.insert(u.id, (s, u.kind));
                    }
                }
            }
            for i in 0..2 {
                let me = i as u8 + 1;
                let Some(plan) = bots[i].build_plan() else { continue };
                for (k, w, below) in short(&g, me, plan) {
                    *why[i].entry((k, w)).or_default() += below;
                }
                for b in g.buildings.iter().filter(|b| b.owner == me && b.complete && g.building_kinds[b.kind].trains.iter().any(|&k| g.units[k].gather.is_empty())) {
                    let slots = g.building_kinds[b.kind].slots as usize;
                    idle[i][0] += slots.saturating_sub(b.active.len()) as f64;
                    idle[i][1] += slots as f64;
                }
                if !s.is_multiple_of(15) {
                    continue;
                }
                let id = |k: usize| g.world.kinds[k].id.clone();
                let mut army: BTreeMap<usize, f64> = plan.army.iter().map(|&(k, n)| (k, n as f64)).collect();
                for &(from, into, n) in &plan.changes {
                    *army.entry(from).or_default() -= n as f64;
                    *army.entry(into).or_default() += n as f64;
                }
                let planned = army.into_iter().filter(|x| x.1 > 0.0).map(|(k, n)| (id(k), n / g.units[k].supply2.max(1) as f64 * worth(&g, k) as f64)).collect();
                let standing = |young: bool| {
                    let mut m: BTreeMap<usize, f64> = BTreeMap::new();
                    for u in g.world.units.iter().filter(|u| u.owner == me && g.units[u.kind].gather.is_empty() && born.get(&u.id).is_some_and(|b| (b.0 + 120 > s) == young)) {
                        *m.entry(u.kind).or_default() += 1.0;
                    }
                    m.into_iter().map(|(k, n)| (id(k), n)).collect::<Vec<_>>()
                };
                let mut known: BTreeMap<usize, f64> = BTreeMap::new();
                for r in bots[i].intel.roster() {
                    *known.entry(r.kind).or_default() += 1.0;
                }
                let has = |r: usize| g.buildings.iter().any(|b| b.owner == me && b.complete && g.building_kinds[b.kind].counts_as.contains(&r));
                let trained = |k: usize| g.units[k].requires.iter().all(|&r| has(r)) && g.buildings.iter().any(|b| b.owner == me && b.complete && g.building_kinds[b.kind].trains.contains(&k));
                let can = Field::armed(&g, g.players[i].faction).into_iter().filter(|&k| made_from(&g, k).map_or_else(|| trained(k), |from| trained(from) && g.units[k].requires.iter().all(|&r| has(r))));
                out.push(Look {
                    seed,
                    pair: p,
                    me,
                    second: s,
                    plan: planned,
                    made: std::mem::take(&mut made[i]).into_iter().map(|(k, w)| (id(k), w)).collect(),
                    old: standing(false),
                    young: standing(true),
                    known: known.into_iter().map(|(k, n)| (id(k), n)).collect(),
                    can: can.map(|k| (id(k), 1.0)).collect(),
                    why: std::mem::take(&mut why[i]).into_iter().map(|((k, w), n)| (format!("{}#{w}", id(k)), n)).collect(),
                    idle: vec![("idle".into(), idle[i][0]), ("places".into(), idle[i][1]), ("supply".into(), g.players[i].supply_used2 as f64 * 50.0 / g.rules.max_supply)],
                });
                idle[i] = [0.0; 2];
            }
        }
        out
    })
    .into_iter()
    .flatten()
    .collect();
    std::fs::write(&file, all.iter().map(|l| l.line() + "\n").collect::<String>()).expect("the matches' file");
    all
}

/// The armies set beside each other at a moment, best first as they'd be if nothing were lost on
/// the way.
const ROWS: [&str; 22] = [
    "best there is, out of everything",
    "best of what it can make now",
    "its choice, if it knew the enemy's army",
    "  the same, of what it can make now",
    "its plan now",
    "its plan two minutes ago",
    "its plan over the last two minutes",
    "  of that, what it could make",
    "what it made in those two minutes",
    "  had everything been unlocked",
    "  had there been places",
    "  had there been supply",
    "  had there been matter",
    "  had there been energy",
    "everything it ever made",
    "its army",
    "  of that, what's older than two minutes",
    "  that, and the plan now for the rest",
    "  that, and the best there is to add to it",
    "its choice for what it had seen of the enemy",
    "  the same, of what it can make now",
    "  and with supply as short as it was",
];

/// What an answer's worth later on: the enemy's army changes while the answer to it is made. Out
/// of the same matches as `follow`.
pub fn stale(a: &Args) -> String {
    const NAMES: [&str; 13] = [
        "the best there is for its army now",
        "the best for its army a minute ago",
        "the best for its army two minutes ago",
        "  for half that, half its whole deck alike",
        "  for half that, half what it's made since then",
        "the bot's choice for its army now",
        "the bot's choice for its army a minute ago",
        "the bot's choice for its army two minutes ago",
        "all the bot's units alike",
        "the best for its whole deck alike",
        "the best of one kind for its army two minutes ago",
        "the best a minute ago, a third of it what was made",
        "the bot's choice a minute ago, the same",
    ];
    let all = looks(a);
    let at: BTreeMap<(u64, usize, u8, u64), &Look> = all.iter().map(|l| ((l.seed, l.pair, l.me, l.second), l)).collect();
    let mut moments: Vec<&Look> = all.iter().filter(|l| l.second >= 300 && l.second.is_multiple_of(120)).collect();
    let mut rng = autorts_sim::rng::Rng::new(6);
    for i in (1..moments.len()).rev() {
        moments.swap(i, rng.below(i as u64 + 1) as usize);
    }
    if a.n > 0 {
        moments.truncate(a.n);
    }
    let results: Vec<Option<(usize, [f64; 13], [f64; 2])>> = each(a.threads, &moments, |_, l| {
        let s = Situation { seed: l.seed, pair: l.pair, me: l.me, minute: (l.second / 60) as u32, theirs: Vec::new(), known: Vec::new(), mine: Vec::new(), built: Vec::new() };
        let of = |ago: u64| at.get(&(l.seed, l.pair, 3 - l.me, l.second - ago)).copied();
        let (now, one, two) = (of(0)?, of(60)?, of(120)?);
        let f = Field::new(&s, super::PLAIN, 0);
        let army = |l: &Look| -> Mix { f.named(3 - s.me, &l.old.iter().chain(&l.young).cloned().collect::<Vec<_>>()).into_iter().map(|(k, n)| (k, n * worth(&f.g, k) as f64)).collect() };
        let (now, one, two) = (army(now), army(one), army(two));
        let sum = |m: &Mix| m.iter().map(|x| x.1).sum::<f64>();
        if [&now, &one, &two].iter().any(|m| sum(m) < 300.0) {
            return None;
        }
        let made: Mix = whole(&(0..8).filter_map(|n| of(n * 15)).flat_map(|l| f.named(3 - s.me, &l.made)).collect());
        let deck: Mix = whole(&Field::armed(&f.g, f.g.player(3 - s.me).faction).into_iter().map(|k| (k, 1.0)).collect());
        let size = sum(&now).clamp(1000.0, 3200.0) as u32;
        let up = all_up(&f.g, l.me);
        let best = |m: &Mix| search(&f, &f.counts(m, size), a.how, &f.kinds, &[], Effort::Quick);
        let bot = |m: &Mix| chosen(&f, &mut composer(&f), &m.iter().map(|&(k, w)| (k, w * size as f64 / sum(m))).collect::<Vec<_>>(), size, &up).unwrap_or_default();
        let old = best(&two);
        // (What gets through of a plan: about a third of what's made is another kind than the
        // plan's, as `follow` has it.)
        let own: Mix = whole(&(0..8).filter_map(|n| at.get(&(l.seed, l.pair, l.me, l.second - n * 15))).flat_map(|l| f.named(s.me, &l.made)).collect());
        let through = |m: &Mix| if m.is_empty() || own.is_empty() { Vec::new() } else { blend(m, &own, 1.0 / 3.0) };
        let (best_one, bot_one) = (best(&one).best, bot(&one));
        let (best_through, bot_through) = (through(&best_one), through(&bot_one));
        let mixes = [best(&now).best, best_one, old.best, best(&blend(&two, &deck, 0.5)).best, best(&blend(&two, &made, 0.5)).best, bot(&now), bot_one, bot(&two), f.kinds.iter().map(|&k| (k, 1.0)).collect(), best(&deck).best, old.alone, best_through, bot_through];
        let foe = f.counts(&now, size);
        let mut t = Tries::new(&f, &foe, a.how, 0);
        Some((l.pair + 1000 * l.seed as usize, mixes.map(|m| if m.is_empty() { f64::NAN } else { t.value(&m, a.layouts) }), [apart(&now, &one), apart(&now, &two)]))
    });
    let done: Vec<_> = results.into_iter().flatten().collect();
    let mut o = String::new();
    let _ = writeln!(o, "{} moments, each against the enemy's army then: share killed less share lost at equal cost", done.len());
    for (i, name) in NAMES.iter().enumerate() {
        let v: Vec<(usize, f64)> = done.iter().map(|r| (r.0, r.1[i])).filter(|x| x.1.is_finite()).collect();
        let less: Vec<(usize, f64)> = done.iter().map(|r| (r.0, r.1[0] - r.1[i])).filter(|x| x.1.is_finite()).collect();
        let _ = writeln!(o, "{name:<52}{}   {} less than the first", shown(stat(&v)), shown(stat(&less)));
    }
    for (i, name) in ["a minute", "two minutes"].iter().enumerate() {
        let (m, e) = stat(&done.iter().map(|r| (r.0, 100.0 * r.2[i])).collect::<Vec<_>>());
        let _ = writeln!(o, "of the enemy's army, another kind than {name} before: {m:.0}% +-{e:.0}");
    }
    o
}

/// From the plan to the army that stands there: what's lost on the way, each step at equal cost
/// against the enemy's real army.
pub fn follow(a: &Args) -> String {
    let all = looks(a);
    let mut sides: BTreeMap<(u64, usize, u8), Vec<&Look>> = BTreeMap::new();
    for l in &all {
        sides.entry((l.seed, l.pair, l.me)).or_default().push(l);
    }
    // Every two minutes from the fourth, where both have an army to speak of.
    let mut moments: Vec<(&Vec<&Look>, usize, &Look)> = Vec::new();
    let same = a.bots[0] == a.bots[1];
    for (&(seed, p, me), v) in sides.iter().filter(|s| same || s.0.2 as usize == s.0.1 % 2 + 1) {
        for (i, l) in v.iter().enumerate().filter(|(_, l)| l.second >= 240 && l.second.is_multiple_of(120)) {
            if let Some(o) = sides.get(&(seed, p, 3 - me)).and_then(|o| o.iter().find(|o| o.second == l.second)) {
                moments.push((v, i, o));
            }
        }
    }
    let mut rng = autorts_sim::rng::Rng::new(5);
    for i in (1..moments.len()).rev() {
        moments.swap(i, rng.below(i as u64 + 1) as usize);
    }
    if a.n > 0 {
        moments.truncate(a.n);
    }
    type Row = (usize, u64, [f64; 22], [f64; 8], [f64; 6], String);
    let results: Vec<Option<Row>> = each(a.threads, &moments, |_, &(v, i, other)| {
        let l = v[i];
        let s = Situation { seed: l.seed, pair: l.pair, me: l.me, minute: (l.second / 60) as u32, theirs: other.old.iter().chain(&other.young).cloned().collect(), known: l.known.clone(), mine: Vec::new(), built: Vec::new() };
        let f = Field::new(&s, super::PLAIN, 0);
        let g = &f.g;
        let mine = |n: &[(String, f64)]| f.named(l.me, n);
        let priced = |m: Vec<(usize, f64)>| -> Mix { m.into_iter().map(|(k, n)| (k, n * worth(g, k) as f64)).collect() };
        let (old, young) = (priced(mine(&l.old)), priced(mine(&l.young)));
        let sum = |m: &Mix| m.iter().map(|x| x.1).sum::<f64>();
        let theirs = priced(f.named(3 - l.me, &s.theirs));
        let (wa, wb) = (sum(&old) + sum(&young), sum(&theirs));
        if wa < 500.0 || wb < 500.0 {
            return None;
        }
        let foe = f.counts(&theirs, ((wa + wb) / 2.0).clamp(1000.0, 3200.0) as u32);
        let window = &v[(i + 1).saturating_sub(8)..=i];
        let can: Vec<usize> = mine(&l.can).into_iter().map(|c| c.0).collect();
        let plan = whole(&mine(&l.plan));
        let before = whole(&mine(&v[i.saturating_sub(8)].plan));
        let over: Mix = whole(&window.iter().flat_map(|l| whole(&mine(&l.plan))).collect());
        let could: Mix = whole(&window.iter().flat_map(|l| { let can: Vec<usize> = mine(&l.can).into_iter().map(|c| c.0).collect(); whole(&mine(&l.plan)).into_iter().filter(|m| can.contains(&m.0)).collect::<Vec<_>>() }).collect());
        let made: Mix = window.iter().flat_map(|l| mine(&l.made)).collect();
        let made_worth = sum(&made).max(0.0);
        let made = whole(&made);
        let ever: Mix = { let mut m: BTreeMap<usize, f64> = BTreeMap::new(); v[..=i].iter().flat_map(|l| mine(&l.made)).for_each(|(k, w)| *m.entry(k).or_default() += w); whole(&m.into_iter().collect()) };
        // What was made, with what one want kept short of the plan put right: that much of what
        // there was too much of is that unit instead.
        let mut why: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for l in window {
            for (name, n) in &l.why {
                if let Some((id, w)) = name.split_once('#')
                    && let Some(k) = g.unit_kind_index(g.player(l.me).faction, id)
                {
                    *why.entry((k, w.parse().unwrap_or(0))).or_default() += n;
                }
            }
        }
        let share = |m: &Mix, k: usize| m.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
        let put_right = |w: usize| -> Mix {
            let mut out: BTreeMap<usize, f64> = made.iter().copied().collect();
            let too_much: Mix = made.iter().map(|&(k, n)| (k, (n - share(&over, k)).max(0.0))).collect();
            let spare: f64 = sum(&too_much).max(1e-9);
            let mut moved = 0.0;
            for &(k, n) in &over {
                let of: f64 = (0..6).map(|w| why.get(&(k, w)).copied().unwrap_or(0.0)).sum();
                let add = (n - share(&made, k)).max(0.0) * if of > 0.0 { why.get(&(k, w)).copied().unwrap_or(0.0) / of } else { 0.0 };
                *out.entry(k).or_default() += add;
                moved += add;
            }
            for (k, n) in too_much {
                *out.entry(k).or_default() -= n / spare * moved;
            }
            whole(&out.into_iter().collect())
        };
        let army: Mix = whole(&old.iter().chain(&young).copied().collect());
        let fresh = sum(&young) / wa;
        let known: Mix = theirs.clone();
        let size = wb as u32;
        let up = all_up(g, l.me);
        let knowing = chosen(&f, &mut composer(&f), &known, size, &up).unwrap_or_default();
        let knowing_can = {
            let mut c = composer(&f);
            c.among = Some(can.iter().copied().collect());
            chosen(&f, &mut c, &known, size, &up).unwrap_or_default()
        };
        let had_seen = priced(f.named(3 - l.me, &l.known));
        let seen = chosen(&f, &mut composer(&f), &had_seen, sum(&had_seen) as u32, &up).unwrap_or_default();
        let seen_can = {
            let mut c = composer(&f);
            c.among = Some(can.iter().copied().collect());
            chosen(&f, &mut c, &had_seen, sum(&had_seen) as u32, &up).unwrap_or_default()
        };
        // (As `Builder::supply_short` has it.)
        let used = l.idle.get(2).map_or(0.0, |x| x.1);
        let seen_short = {
            let mut c = composer(&f);
            c.among = Some(can.iter().copied().collect());
            c.by_supply = if used >= 75.0 { 100 } else if used >= 50.0 { 67 } else if used >= 25.0 { 33 } else { 0 };
            chosen(&f, &mut c, &had_seen, sum(&had_seen) as u32, &up).unwrap_or_default()
        };
        let best = search(&f, &foe, a.how, &f.kinds, std::slice::from_ref(&knowing), Effort::Quick).best;
        let best_can = if can.is_empty() { Vec::new() } else { search(&f, &foe, a.how, &can, std::slice::from_ref(&knowing_can), Effort::Quick).best };
        // What to add to what's older than two minutes: each kind it can make, then the likeliest
        // two and two.
        let add = {
            let mut t = Tries::new(&f, &foe, a.how, 1000);
            let with = |m: &Mix| if old.is_empty() { m.clone() } else { blend(&old, m, fresh.max(0.05)) };
            let mut one: Vec<(f64, Mix)> = can.iter().map(|&k| vec![(k, 1.0)]).map(|m| (t.value(&with(&m), 2), m)).collect();
            one.sort_by(|a, b| b.0.total_cmp(&a.0));
            one.truncate(4);
            let two: Vec<Mix> = (0..one.len()).flat_map(|i| (i + 1..one.len()).map(move |j| (i, j))).map(|(i, j)| blend(&one[i].1, &one[j].1, 0.5)).collect();
            one.extend(two.into_iter().map(|m| (0.0, m)));
            for m in one.iter_mut() {
                m.0 = t.value(&with(&m.1), 4);
            }
            one.sort_by(|a, b| b.0.total_cmp(&a.0));
            one.first().map_or(Vec::new(), |m| with(&m.1))
        };
        let none: Mix = Vec::new();
        let fixed: Vec<Mix> = (0..5).map(|w| if made_worth < 150.0 { none.clone() } else { put_right(w) }).collect();
        let made = if made_worth < 150.0 { none.clone() } else { made };
        let rest = if old.is_empty() { plan.clone() } else { blend(&old, &plan, fresh.max(0.05)) };
        let mut t = Tries::new(&f, &foe, a.how, 0);
        let mixes = [&best, &best_can, &knowing, &knowing_can, &plan, &before, &over, &could, &made, &fixed[0], &fixed[1], &fixed[2], &fixed[3], &fixed[4], &ever, &army, &old, &rest, &add, &seen, &seen_can, &seen_short];
        let values = mixes.map(|m| if m.is_empty() { f64::NAN } else { t.value(m, a.layouts) });
        let some = |m: &Mix, x: f64| if m.is_empty() { f64::NAN } else { x };
        let idle: Vec<f64> = (0..2).map(|n| window.iter().filter_map(|l| l.idle.get(n)).map(|x| x.1).sum()).collect();
        let odds = [
            some(&made, apart(&made, &over)),
            apart(&plan, &before),
            apart(&army, &plan),
            fresh,
            made_worth / wa,
            some(&could, apart(&could, &over)),
            some(&made, made.iter().filter(|m| over.iter().any(|o| o.0 == m.0)).map(|m| m.1).sum::<f64>()),
            idle[0] / idle[1].max(1.0),
        ];
        let all_why: f64 = why.values().sum::<f64>().max(1e-9);
        let reasons = std::array::from_fn(|w| why.iter().filter(|x| x.0.1 == w).map(|x| x.1).sum::<f64>() / all_why);
        let line = format!("{} | theirs {} | plan {} | made {} | army {} | best {} | {}", s.says(), says_mix(&f, &theirs), says_mix(&f, &plan), says_mix(&f, &made), says_mix(&f, &army), says_mix(&f, &best), values.map(|v| format!("{v:+.2}")).join(" "));
        Some((l.pair + 1000 * l.seed as usize, l.second / 60, values, odds, reasons, line))
    });
    let done: Vec<Row> = results.into_iter().flatten().collect();
    let mut o = String::new();
    if a.log {
        for r in &done {
            let _ = writeln!(o, "{}", r.5);
        }
    }
    let of = |i: usize| -> (f64, f64) { stat(&done.iter().map(|r| (r.0, r.2[i])).filter(|x| x.1.is_finite()).collect::<Vec<_>>()) };
    let step = |i: usize, j: usize| -> String { shown(stat(&done.iter().map(|r| (r.0, r.2[i] - r.2[j])).filter(|x| x.1.is_finite()).collect::<Vec<_>>())) };
    let _ = writeln!(o, "{} moments of {} matches, share killed less share lost at equal cost against the enemy's army then", done.len(), sides.len() / 2);
    for (i, name) in ROWS.iter().enumerate() {
        let _ = writeln!(o, "{name:<44}{}", shown(of(i)));
    }
    let _ = writeln!(o, "what each step costs:");
    for (name, i, j) in [
        ("choosing: best there is, and its choice knowing the enemy", 0, 2),
        ("  the same out of what it can make now", 1, 3),
        ("not knowing: that, and its choice for what it had seen", 2, 19),
        ("  the same out of what it can make now", 3, 20),
        ("supply: that, and choosing by supply as short as it was", 20, 21),
        ("its age, and buildings to come: that, and its plan", 21, 4),
        ("the plan moving: its plan now, and over two minutes", 4, 6),
        ("tech: that, and what of it it could make", 6, 7),
        ("places, money, supply: that, and what it made", 7, 8),
        ("  put right for tech", 9, 8),
        ("  put right for places", 10, 8),
        ("  put right for supply", 11, 8),
        ("  put right for matter", 12, 8),
        ("  put right for energy", 13, 8),
        ("what lived from before: what it made, and its army", 8, 15),
        ("losses: everything it ever made, and its army", 14, 15),
        ("all of it: its plan, and its army", 4, 15),
        ("the most two minutes' making could do: and its army", 18, 15),
        ("  and with the plan for it", 17, 15),
    ] {
        let _ = writeln!(o, "  {name:<60}{}", step(i, j));
    }
    let odd = |i: usize| stat(&done.iter().map(|r| (r.0, 100.0 * r.3[i])).filter(|x| x.1.is_finite()).collect::<Vec<_>>());
    for (i, name) in ["of what it made, another kind than the plan's", "of the plan, moved in two minutes", "of the army, another kind than the plan's", "of the army, younger than two minutes", "made in two minutes, of the army's worth", "of the plan, couldn't be made", "of what it made, kinds in the plan", "places to make fighters idle"].iter().enumerate() {
        let (m, e) = odd(i);
        let _ = writeln!(o, "  {name:<48}{m:>6.0}% +-{e:.0}");
    }
    let _ = writeln!(o, "  why what's below its share of the plan isn't being made: {}", WHY.iter().enumerate().map(|(w, name)| format!("{name} {:.0}%", 100.0 * done.iter().map(|r| r.4[w]).sum::<f64>() / done.len().max(1) as f64)).collect::<Vec<_>>().join(", "));
    for m in [4, 6, 8, 10, 12, 14] {
        let r: Vec<&Row> = done.iter().filter(|r| r.1 == m).collect();
        if r.len() >= 5 {
            let of = |i: usize| { let v: Vec<f64> = r.iter().map(|r| r.2[i]).filter(|x| x.is_finite()).collect(); super::mean(&v) };
            let _ = writeln!(o, "  at {m} minutes, {} of them: best {:+.2}, choice knowing {:+.2}, plan {:+.2}, made {:+.2}, army {:+.2}, best to add {:+.2}", r.len(), of(0), of(2), of(4), of(8), of(15), of(18));
        }
    }
    o
}

/// The bot's chooser run along those matches as it runs in one, a second at a time, on what one
/// side knew and had at the time: what its plan's worth at each moment against the army the enemy
/// really had. (Asked afresh each time, as `judge` asks it, an answer that comes from trials
/// against armies the enemy no longer has isn't seen.)
pub fn along(a: &Args) -> String {
    /// Seconds from one look at a match to the next.
    const APART: u64 = 15;
    let all = looks(a);
    let mut sides: BTreeMap<(u64, usize, u8), Vec<&Look>> = BTreeMap::new();
    for l in &all {
        sides.entry((l.seed, l.pair, l.me)).or_default().push(l);
    }
    // (So many of the sides, from all over.)
    let every = if a.n == 0 { 1 } else { (sides.len() / a.n).max(1) };
    let of: Vec<(&(u64, usize, u8), &Vec<&Look>)> = sides.iter().enumerate().filter(|(i, _)| i % every == 0).map(|(_, s)| s).collect();
    let results: Vec<Vec<(usize, u64, [f64; 4], f64)>> = each(a.threads, &of, |_, &(&(seed, pair, me), v)| {
        let s = Situation { seed, pair, me, minute: 0, theirs: Vec::new(), known: Vec::new(), mine: Vec::new(), built: Vec::new() };
        let f = Field::new(&s, super::PLAIN, 0);
        let g = &f.g;
        autorts_bot::fight::try_fights_at(5);
        let mut c = composer(&f);
        let priced = |who: u8, m: &[(String, f64)]| -> Vec<(usize, u32)> { f.named(who, m).into_iter().map(|(k, n)| (k, (n * worth(g, k) as f64).round() as u32)).collect() };
        let sum = |m: &[(usize, u32)]| m.iter().map(|x| x.1).sum::<u32>();
        let mix = |m: Vec<(usize, u32)>| -> Mix { m.into_iter().map(|(k, w)| (k, w as f64)).collect() };
        let mut was: BTreeMap<usize, u32> = BTreeMap::new();
        let mut plans: Vec<Mix> = Vec::new();
        let mut out = Vec::new();
        for (i, l) in v.iter().enumerate() {
            // (As `Builder::take_stock` has it.)
            let known = priced(3 - me, &l.known);
            let army = priced(me, &l.old.iter().chain(&l.young).cloned().collect::<Vec<_>>());
            let mut now: BTreeMap<usize, u32> = known.iter().copied().collect();
            for (k, w) in std::mem::take(&mut was) {
                let n = now.entry(k).or_default();
                *n = (*n).max(w * 37 / 40);
            }
            was = now;
            let (seen, mine) = (sum(&known), sum(&army));
            let reckoned = seen.max((seen + mine) / 2).max(300);
            let window = &v[i.saturating_sub(7)..=i];
            let spends = window.iter().flat_map(|l| &l.made).map(|x| x.1.max(0.0)).sum::<f64>() / (APART * window.len() as u64) as f64;
            let up: BTreeSet<usize> = f.named(me, &l.can).into_iter().flat_map(|k| c.tech_for(k.0).unwrap_or(&[]).to_vec()).collect();
            let used = l.idle.get(2).map_or(0.0, |x| x.1);
            c.enemy_worth = reckoned;
            c.by_supply = if used >= 75.0 { 100 } else if used >= 50.0 { 67 } else if used >= 25.0 { 33 } else { 0 };
            c.means = Means { army: army.clone(), small: mine < 600, later: ((spends * 180.0) as u32).max(1000), seen: seen as f64 / reckoned as f64, past: was.iter().map(|(&k, &w)| (k, w)).collect(), ..Means::default() };
            let mut theirs: Vec<(usize, i64)> = known.iter().map(|&(k, w)| (k, w as i64)).collect();
            theirs.sort_by_key(|&(k, w)| (std::cmp::Reverse(w), k));
            let mut plan = None;
            for second in 0..APART {
                c.means.trials = if c.search.as_ref().is_some_and(|s| s.known() < 40) { 4 } else { 1 };
                let got = c.compose(g, &theirs, &up, &up);
                if second == 0 {
                    plan = got;
                }
            }
            let plan = plan.map_or(Vec::new(), |c| whole(&by_worth(&f, &c.army, &[])));
            plans.push(plan.clone());
            let Some(other) = sides.get(&(seed, pair, 3 - me)).and_then(|o| o.iter().find(|o| o.second == l.second)) else { continue };
            let theirs = mix(priced(3 - me, &other.old.iter().chain(&other.young).cloned().collect::<Vec<_>>()));
            let worth_of = |m: &Mix| m.iter().map(|x| x.1).sum::<f64>();
            if l.second < 240 || !l.second.is_multiple_of(60) || plan.is_empty() || mine < 500 || worth_of(&theirs) < 500.0 {
                continue;
            }
            let foe = f.counts(&theirs, ((mine as f64 + worth_of(&theirs)) / 2.0).clamp(1000.0, 3200.0) as u32);
            let old = mix(priced(me, &l.old));
            let fresh = (1.0 - worth_of(&old) / mine as f64).max(0.05);
            let rest = if old.is_empty() { plan.clone() } else { blend(&old, &plan, fresh) };
            let last = |n: usize| &plans[plans.len().saturating_sub(n)..];
            let over = whole(&last(8).iter().flatten().copied().collect());
            let mut t = Tries::new(&f, &foe, a.how, 0);
            let values = [&plan, &last(5)[0], &over, &rest].map(|m| if m.is_empty() { f64::NAN } else { t.value(m, a.layouts) });
            out.push((pair + 1000 * seed as usize, l.second / 60, values, apart(&plan, &last(9)[0])));
        }
        out
    });
    let done: Vec<_> = results.into_iter().flatten().collect();
    let mut o = String::new();
    let _ = writeln!(o, "{} moments of {} sides, each against the enemy's army then: share killed less share lost at equal cost", done.len(), of.len());
    for (i, name) in ["its plan", "its plan a minute ago", "its plan over the last two minutes", "what's older than two minutes, and its plan for the rest"].iter().enumerate() {
        let _ = writeln!(o, "{name:<60}{}", shown(stat(&done.iter().map(|r| (r.0, r.2[i])).filter(|x| x.1.is_finite()).collect::<Vec<_>>())));
    }
    let (m, e) = stat(&done.iter().map(|r| (r.0, 100.0 * r.3)).filter(|x| x.1.is_finite()).collect::<Vec<_>>());
    let _ = writeln!(o, "of the plan, moved in two minutes: {m:.0}% +-{e:.0}");
    for (from, to) in [(4, 5), (6, 7), (8, 9), (10, 11), (12, 16)] {
        let v: Vec<(usize, f64)> = done.iter().filter(|r| (from..=to).contains(&r.1)).map(|r| (r.0, r.2[0])).collect();
        if v.len() >= 5 {
            let _ = writeln!(o, "  its plan at {from} to {to} minutes, {} of them: {}", v.len(), shown(stat(&v)));
        }
    }
    o
}
