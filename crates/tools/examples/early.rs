//! SCRATCH (not committed): how the first five minutes go, for drafted decks.
//! early --bots v5,rush --pairs 28 --seed 140 [--from N] [--full] [--build] [--map M]
use std::collections::BTreeMap;
use std::fs::File;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use autorts_bot::matches::{MapChoice, Setup, step};
use autorts_bot::planner::worth;
use autorts_sim::cards::{self, Deck};
use autorts_sim::game::MAPS;
use autorts_sim::terrain::TILE;
use autorts_sim::world::TICKS_PER_SECOND;

struct Turn(#[allow(dead_code)] File);
impl Turn {
    fn take(places: usize) -> Turn {
        let dir = std::env::temp_dir().join("autorts-turns");
        std::fs::create_dir_all(&dir).unwrap();
        loop {
            for i in 0..places {
                if let Ok(f) = File::create(dir.join(format!("{i}.lock"))) && f.try_lock().is_ok() {
                    return Turn(f);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

const MARKS: [u64; 13] = [90, 95, 100, 105, 120, 135, 150, 165, 180, 210, 240, 300, 360];

#[derive(Default, Clone)]
struct One {
    pair: usize,
    first: usize,
    what: String,
    score: f64,
    minutes: f64,
    /// name -> value
    v: BTreeMap<String, f64>,
    built: Vec<String>,
}

#[path = "../src/speed.rs"]
mod speed;
static WATCH: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let bots: Vec<String> = get("--bots").unwrap_or("v5,rush".into()).split(',').map(|s| s.to_string()).collect();
    let pairs: usize = get("--pairs").map_or(28, |v| v.parse().unwrap());
    let seed: u64 = get("--seed").map_or(140, |v| v.parse().unwrap());
    let from: usize = get("--from").map_or(0, |v| v.parse().unwrap());
    let cap: u64 = get("--cap").map_or(30, |v| v.parse().unwrap());
    let build = args.iter().any(|a| a == "--build");
    let only: Option<usize> = get("--only").map(|v| v.parse().unwrap());
    speed::at_full_speed();
    WATCH.set(get("--watch").map(|v| v.parse().unwrap())).unwrap();
    let places = std::thread::available_parallelism().map_or(8, |n| n.get()).saturating_sub(4).max(1);
    let jobs: Vec<(usize, usize)> = (from..from + pairs).flat_map(|p| [(p, 0), (p, 1)]).filter(|j| only.is_none_or(|o| o == j.1)).collect();
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<One>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..places.min(jobs.len()) {
            s.spawn(|| {
                while let Some(&(p, k)) = jobs.get(next.fetch_add(1, Relaxed)) {
                    let _t = Turn::take(places);
                    let r = play(p, k, seed, &bots, cap);
                    done.lock().unwrap().push(r);
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| (d.pair, d.first));
    let g = |d: &One, k: &str| d.v.get(k).copied();
    for d in &done {
        let show = |k: &str| g(d, k).map_or("-".into(), |v| format!("{v:.0}"));
        println!(
            "pair {}.{} {} score {} {:.1}min | place put up {} done {} hall2 {} | exposed {} incoming {} hits home {} base seen {} army seen {} | fighters me/them 120 {}/{} 150 {}/{} 180 {}/{} 240 {}/{} 300 {}/{} | workers 180 {}/{} 240 {}/{}",
            d.pair, d.first, d.what, d.score, d.minutes, show("place"), show("place_done"), show("hall2"), show("exposed"), show("incoming"), show("hit"), show("seen_base"), show("seen_army"),
            show("f120"), show("F120"), show("f150"), show("F150"), show("f180"), show("F180"), show("f240"), show("F240"), show("f300"), show("F300"), show("w180"), show("W180"), show("w240"), show("W240")
        );
        if build {
            for m in [95, 100, 105, 120, 150] {
                print!("    @{m}:");
                for k in ["~eready", "~myready", "~byplaces", "~eworkers", "~ebases", "~eplaces", "known", "A", "w", "~exposed"] { print!(" {k} {}", show(&format!("{k}{m:03}"))); }
                println!();
            }
            println!("    {}", d.built.join(" "));
        }
    }
    let mut by: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    for d in &done {
        by.entry(d.pair).or_default().push(d.score);
    }
    let sc: Vec<f64> = by.values().map(|v| v.iter().sum::<f64>() / v.len() as f64).collect();
    let mean = |v: &[f64]| if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 };
    let m = mean(&sc);
    let e = (sc.iter().map(|s| (s - m).powi(2)).sum::<f64>() / (sc.len().max(2) - 1) as f64 / sc.len() as f64).sqrt();
    println!("score {:.1} +-{:.1} of {} pairs; won {} lost {} neither {}", 100.0 * m, 100.0 * e, sc.len(), done.iter().filter(|d| d.score == 1.0).count(), done.iter().filter(|d| d.score == 0.0).count(), done.iter().filter(|d| d.score == 0.5).count());
    let won: Vec<&One> = done.iter().filter(|d| d.score == 1.0).collect();
    let lost: Vec<&One> = done.iter().filter(|d| d.score < 1.0).collect();
    let keys: std::collections::BTreeSet<String> = done.iter().flat_map(|d| d.v.keys().cloned()).collect();
    println!("{:<26}{:>10}{:>6}{:>10}{:>6}{:>10}", "", "won", "n", "lost", "n", "all");
    for k in keys {
        let of = |v: &[&One]| -> Vec<f64> { v.iter().filter_map(|d| g(d, &k)).collect() };
        let all: Vec<&One> = done.iter().collect();
        println!("{k:<26}{:>10.1}{:>6}{:>10.1}{:>6}{:>10.1}", mean(&of(&won)), of(&won).len(), mean(&of(&lost)), of(&lost).len(), mean(&of(&all)));
    }
}

fn play(n: usize, k: usize, seed: u64, bots: &[String], cap: u64) -> One {
    let setups = cards::setups().len();
    let s0 = (seed << 20) + n as u64 * 2;
    let decks = [Deck::drafted_on(n % setups, s0), Deck::drafted_on((n + n / setups) % setups, s0 + 1)];
    let map = MAPS[n % MAPS.len()].0;
    let who = [k, 1 - k];
    let mut setup = Setup::new([0, 0], [&bots[who[0]], &bots[who[1]]], seed + n as u64, cap as u32);
    setup.map = MapChoice::Named(map.to_string());
    setup.custom = [0, 1].map(|i| Some(cards::faction(&decks[i]).unwrap().to_toml()));
    let (mut g, mut bs) = setup.start().unwrap();
    let me = who.iter().position(|&b| b == 0).unwrap();
    let (mp, tp) = (me as u8 + 1, 2 - me as u8);
    let mut o = One { pair: n, first: k, what: format!("{} {}v{}", map, cards::setups()[decks[me].setup].id, cards::setups()[decks[1 - me].setup].id), ..Default::default() };
    let fights: Vec<bool> = (0..g.units.len()).map(|k| g.units[k].gather.is_empty() && autorts_bot::intel::fights(&g, k)).collect();
    let trains = |b: usize, g: &autorts_sim::game::Game| g.building_kinds[b].trains.iter().any(|&u| fights[u]) && !g.building_kinds[b].trains.iter().any(|&u| !g.units[u].gather.is_empty());
    let sec = TICKS_PER_SECOND as u64;
    let mut had: std::collections::BTreeSet<u32> = g.buildings.iter().map(|b| b.id).collect();
    let mut had2 = had.clone();
    let mut eready: f64 = 999.0;
    let mut units: std::collections::BTreeSet<u32> = Default::default();
    let mut spent: BTreeMap<(bool, &str), f64> = BTreeMap::new();
    let mut winner = None;
    let mut workers_dead = 0usize;
    let mut was: BTreeMap<u32, (u8, usize)> = BTreeMap::new();
    while g.world.tick < cap * 60 * sec && winner.is_none() {
        step(&mut g, &mut bs);
        if !g.world.tick.is_multiple_of(sec) {
            continue;
        }
        let s = g.world.tick / sec;
        winner = g.winner();
        if let Some(every) = *WATCH.get().unwrap() && s % every == 0 {
            let (w, h) = (g.world.map.width(), g.world.map.height());
            if s == every {
                println!("MAP {w} {h}");
                for y in 0..h { println!("ROW {}", (0..w).map(|x| if g.world.is_blocked(x as i32, y as i32) { '#' } else { '.' }).collect::<String>()); }
                for n in &g.nodes { println!("NODE {} {} {} {} {:?}", n.rect.0, n.rect.1, n.rect.2, n.rect.3, n.resource); }
            }
            let t = bs[me].tactics.as_ref();
            println!("T {s} me={mp} {} | m {} | {}", t.map_or(String::new(), |t| format!("{:?} exposed {} incoming {} reckoned {} holds {} obj", t.mode, t.exposed, t.incoming, t.reckoned, t.hold_back)), g.player(mp).matter(), bs[me].plan_says(&g));
            for b in &g.buildings { println!("B {} {} {} {} {} {} {}", b.owner, g.building_kinds[b.kind].id, b.x, b.y, g.building_kinds[b.kind].w, g.building_kinds[b.kind].h, b.complete as u8); }
            for u in g.world.units.iter().filter(|u| !u.hidden) {
                let f = g.fighter(u.id);
                println!("U {} {} {} {} {} {} {} {}", u.owner, u.id, u.pos.x, u.pos.y, if fights[u.kind] { "f" } else if !g.units[u.kind].gather.is_empty() { "w" } else { "s" }, f.map_or(100, |f| f.hp * 100 / g.max_hp(u.kind).max(1)), g.world.kinds[u.kind].id, f.map_or(String::new(), |f| format!("{:?}", f.order).replace(' ', "")));
            }
        }
        for b in g.buildings.iter() {
            let kd = &g.building_kinds[b.kind];
            if b.owner == tp && !had2.insert(b.id) || b.owner == mp && had.contains(&b.id) { continue; }
            if s < 3 { continue; }
            let cost = (kd.cost.matter + kd.cost.energy) as f64;
            let what = if !kd.dropoff.is_empty() { "hall" } else if trains(b.kind, &g) && kd.requires.is_empty() { "dens" } else if kd.supply_provided2 > 0 { "depot" } else { "tech" };
            *spent.entry((b.owner == mp, what)).or_default() += cost;
        }
        for u in g.world.units.iter() {
            if s >= 2 && units.insert(u.id) {
                let c = g.units[u.kind].cost;
                *spent.entry((u.owner == mp, if g.units[u.kind].gather.is_empty() { "army" } else { "workers" })).or_default() += (c.matter + c.energy) as f64;
            } else if s < 2 { units.insert(u.id); }
        }
        if MARKS.contains(&s) {
            for (&(mine, what), &c) in &spent {
                o.v.insert(format!("{} spent {what} {s:03}", if mine { "me" } else { "them" }), c);
            }
            for (mine, p) in [("me", mp), ("them", tp)] {
                o.v.insert(format!("{mine} gathered {s:03}"), g.player(p).gathered_matter_milli as f64 / 1000.0);
            }
        }
        for b in g.buildings.iter().filter(|b| b.owner == mp) {
            if had.insert(b.id) {
                o.built.push(format!("{}@{}", g.building_kinds[b.kind].id, s));
                if trains(b.kind, &g) {
                    o.v.entry("place".into()).or_insert(s as f64);
                }
                if !g.building_kinds[b.kind].dropoff.is_empty() {
                    o.v.entry("hall2".into()).or_insert(s as f64);
                }
            }
            if trains(b.kind, &g) && b.complete {
                o.v.entry("place_done".into()).or_insert(s as f64);
            }
        }
        for b in g.buildings.iter().filter(|b| b.owner == tp) {
            if trains(b.kind, &g) {
                o.v.entry("Place".into()).or_insert(s as f64);
                if b.complete { o.v.entry("Place_done".into()).or_insert(s as f64); }
            }
        }
        let army = |p: u8| g.world.units.iter().filter(|u| u.owner == p && fights[u.kind]).map(|u| worth(&g, u.kind) as f64).sum::<f64>();
        let count = |p: u8, f: bool| g.world.units.iter().filter(|u| u.owner == p && if f { fights[u.kind] } else { !g.units[u.kind].gather.is_empty() }).count() as f64;
        if count(mp, true) > 0.0 { o.v.entry("first_fighter".into()).or_insert(s as f64); }
        if count(tp, true) > 0.0 { o.v.entry("First_fighter".into()).or_insert(s as f64); }
        workers_dead += was.iter().filter(|(id, (p, k))| *p == mp && !g.units[*k].gather.is_empty() && g.world.unit(**id).is_none()).count();
        was = g.world.units.iter().map(|u| (u.id, (u.owner, u.kind))).collect();
        if s == 300 { o.v.insert("workers_dead300".into(), workers_dead as f64); }
        if s == 360 { o.v.insert("workers_dead360".into(), workers_dead as f64); }
        let homes: Vec<_> = g.buildings.iter().filter(|b| b.owner == mp).map(|b| g.building_center(b)).collect();
        let near = g.world.units.iter().filter(|u| u.owner == tp && fights[u.kind] && homes.iter().any(|h| h.dist(u.pos) < 12 * TILE as i64)).count();
        if near >= 2 { o.v.entry("hit".into()).or_insert(s as f64); }
        if let Some(t) = &bs[me].tactics {
            if t.exposed { o.v.entry("exposed".into()).or_insert(s as f64); }
            if t.incoming && t.exposed { o.v.entry("incoming".into()).or_insert(s as f64); }
            if s <= 300 && s > 60 {
                *o.v.entry("exposed_s60_300".into()).or_default() += t.exposed as u32 as f64;
            }
        }
        let intel = &bs[me].intel;
        let (ex, ey) = intel.enemy_home.tile();
        if g.visible(mp, ex, ey) { o.v.entry("seen_base".into()).or_insert(s as f64); }
        if intel.roster().next().is_some() { o.v.entry("seen_army".into()).or_insert(s as f64); }
        if MARKS.contains(&s) {
            if let Some(k) = intel.known.values().filter(|k| trains(k.kind, &g)).map(|k| k.ready_at / sec).min() { eready = k as f64; }
            o.v.insert(format!("~eready{s:03}"), eready);
            let myready = g.buildings.iter().filter(|b| b.owner == mp && trains(b.kind, &g)).map(|b| if b.complete { 0 } else { s + b.build_ticks_left as u64 / sec }).min().unwrap_or(999);
            o.v.insert(format!("~myready{s:03}"), myready as f64);
            if let Some(t) = &bs[me].tactics {
                o.v.insert(format!("~all_in{s:03}"), t.all_in as u32 as f64);

                o.v.insert(format!("~eworkers_known{s:03}"), intel.enemy_workers().count() as f64);
            }
            o.v.insert(format!("p{s:03}"), g.buildings.iter().filter(|b| b.owner == mp && b.complete && trains(b.kind, &g)).count() as f64);
            o.v.insert(format!("h{s:03}"), g.buildings.iter().filter(|b| b.owner == mp && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).count() as f64);
            o.v.insert(format!("H{s:03}"), g.buildings.iter().filter(|b| b.owner == tp && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).count() as f64);
            let known: f64 = intel.roster().map(|r| worth(&g, r.kind) as f64).sum();
            for (k, v) in [("f", count(mp, true)), ("F", count(tp, true)), ("w", count(mp, false)), ("W", count(tp, false)), ("a", army(mp)), ("A", army(tp)), ("known", known), ("reckoned", bs[me].tactics.as_ref().map_or(0.0, |t| t.reckoned as f64)), ("m", g.player(mp).matter() as f64)] {
                o.v.insert(format!("{k}{s:03}"), v);
            }
        }
    }
    let all = |p: u8| g.world.units.iter().filter(|u| u.owner == p).map(|u| if g.units[u.kind].gather.is_empty() { worth(&g, u.kind) as f64 } else { 60.0 }).sum::<f64>();
    o.score = winner.map_or(if all(mp) > 2.0 * all(tp) { 1.0 } else if all(tp) > 2.0 * all(mp) { 0.0 } else { 0.5 }, |w| (w == mp) as u32 as f64);
    if std::env::args().any(|a| a == "--json") { println!("J {:?}", o.v); }
    o.minutes = g.world.tick as f64 / sec as f64 / 60.0;
    o
}
