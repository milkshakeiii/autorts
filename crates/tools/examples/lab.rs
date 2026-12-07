//! The pricing lab (exploration, for the scoring work Henry asked for on
//! 2026-12-06): how much a unit's stats are worth in fights.
//!
//! A test unit is fought against a panel of opponent armies on the practice
//! field, both sides run by the tactical layer. For each panel army it finds how
//! many test units it takes to tie; the unit's value is the average of 1/n.
//!
//! `cargo run --release -p autorts-tools --example lab -- [filter]` tries the
//! stat variants whose names contain `filter` (all of them without one);
//! `-- units` tries the real Terran and Zerg units as they are.

use autorts_bot::fight::{Side, SimUnit, predict};
use autorts_sim::data::{AttackType, Area, AreaShape, Faction, FactionInfo, Movement, TERRAN_TOML, Targets, Unit, ZERG_TOML};
use autorts_sim::game::Game;
use autorts_sim::terrain::{Pos, SUB, TILE};

const MAX_N: usize = 90;

fn block(g: &Game, kind: usize, n: usize, x: i32, y: i32, dir: i32) -> Vec<SimUnit> {
    let step = 2 * g.world.kinds[kind].radius + 2 * SUB;
    let rows = 10usize;
    (0..n)
        .map(|i| {
            let (col, row) = ((i / rows) as i32, (i % rows) as i32);
            let p = Pos::new(x * TILE + dir * col * step, y * TILE + (row - rows as i32 / 2) * step);
            SimUnit { kind, pos: p, hp: g.max_hp(kind) }
        })
        .collect()
}

fn army(g: &Game, parts: &[(&str, usize)]) -> Side {
    let mut s = Side::default();
    let mut col = 0;
    for &(id, n) in parts {
        let k = g.world.kind_index(id).unwrap();
        let b = block(g, k, n, 44, 24, 1);
        let shift = col * (2 * g.world.kinds[k].radius + 2 * SUB);
        s.units.extend(b.into_iter().map(|mut u| {
            u.pos.x += shift;
            u
        }));
        col += n.div_ceil(10) as i32;
    }
    s
}

/// The score of `n` test units against an army: their share destroyed less
/// ours. `None` when nobody touched anybody.
fn score(g: &Game, kind: usize, n: usize, theirs: &Side) -> Option<f64> {
    if n == 0 {
        return Some(-1.0);
    }
    let mine = Side { units: block(g, kind, n, 28, 24, -1), buildings: Vec::new() };
    let p = predict(g, 1, &mine, theirs, 45, true);
    if p.mine_lost == 0 && p.theirs_lost == 0 {
        return None;
    }
    Some(p.theirs_lost as f64 / p.theirs.max(1) as f64 - p.mine_lost as f64 / p.mine.max(1) as f64)
}

/// How many it takes to tie (fractional), or None if not even MAX_N do.
fn tie(g: &Game, kind: usize, theirs: &Side) -> Option<f64> {
    let s = |n: usize| score(g, kind, n, theirs).unwrap_or(-1.0);
    // Find the first n with a positive score: doubling, then halving.
    let mut hi = 1;
    let mut s_hi = s(1);
    while s_hi <= 0.0 {
        if hi >= MAX_N {
            return None;
        }
        hi = (hi * 2).min(MAX_N);
        s_hi = s(hi);
    }
    let mut lo = hi / 2;
    let mut s_lo = s(lo);
    if s_lo > 0.0 {
        lo = 0;
        s_lo = -1.0;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        let sm = s(mid);
        if sm > 0.0 {
            hi = mid;
            s_hi = sm;
        } else {
            lo = mid;
            s_lo = sm;
        }
    }
    Some(lo as f64 + (0.0 - s_lo) / (s_hi - s_lo).max(1e-9))
}

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default();
    let terran = Faction::parse(TERRAN_TOML).unwrap();
    let zerg = Faction::parse(ZERG_TOML).unwrap();
    let marine = terran.unit("marine").unwrap().clone();
    let ling = zerg.unit("zergling").unwrap().clone();

    // The variants: (name, unit).
    let mut variants: Vec<(String, Unit)> = Vec::new();
    let mut add = |name: &str, base: &Unit, f: &dyn Fn(&mut Unit)| {
        let mut u = base.clone();
        u.id = format!("lab_{}", variants.len());
        u.name = name.to_string();
        u.abilities.retain(|a| !matches!(a, autorts_sim::data::Ability::Invisibility { .. }));
        u.requires.clear();
        f(&mut u);
        variants.push((name.to_string(), u));
    };
    let m = &marine;
    add("rifle", m, &|_| {});
    for k in [0.5, 1.5, 2.0, 3.0] {
        add(&format!("rifle hp x{k}"), m, &|u| u.health *= k);
    }
    for k in [0.5, 1.5, 2.0, 3.0] {
        add(&format!("rifle dmg x{k}"), m, &|u| u.attacks[0].damage *= k);
    }
    for k in [2.0, 1.5, 0.67] {
        add(&format!("rifle cooldown x{k}"), m, &|u| u.attacks[0].cooldown *= k);
    }
    for r in [1.0, 2.0, 6.0, 8.0] {
        add(&format!("rifle range {r}"), m, &|u| u.attacks[0].range = r);
    }
    for k in [0.5, 1.5, 2.0] {
        add(&format!("rifle speed x{k}"), m, &|u| u.speed *= k);
    }
    for d in [20.0, 40.0] {
        add(&format!("rifle all def +{d}"), m, &|u| {
            u.defenses.melee += d;
            u.defenses.ranged += d;
            u.defenses.special += d;
        });
    }
    add("rifle ranged def +40", m, &|u| u.defenses.ranged += 40.0);
    add("rifle hits ground only", m, &|u| u.attacks[0].targets = Targets::Ground);
    add("rifle hits air only", m, &|u| u.attacks[0].targets = Targets::Air);
    add("rifle flies", m, &|u| u.movement = vec![Movement::Fly]);
    for s in [2u32, 3] {
        add(&format!("rifle size {s}"), m, &|u| u.size = s);
    }
    for s in [4.0, 10.0] {
        add(&format!("rifle sight {s}"), m, &|u| u.sight = s);
    }
    for r in [0.5, 1.0, 2.0] {
        add(&format!("rifle regen {r}/s"), m, &|u| u.health_regen = r);
    }
    for r in [0.5, 1.0] {
        add(&format!("rifle splash {r}"), m, &|u| u.attacks[0].area = Some(Area { shape: AreaShape::Splash, radius: r, full_radius: None }));
    }
    add("rifle min range 2", m, &|u| u.attacks[0].min_range = 2.0);
    add("rifle melee type", m, &|u| u.attacks[0].kind = AttackType::Melee);
    add("rifle special type", m, &|u| u.attacks[0].kind = AttackType::Special);
    let l = &ling;
    add("claw", l, &|_| {});
    for k in [0.5, 2.0, 3.0] {
        add(&format!("claw hp x{k}"), l, &|u| u.health *= k);
    }
    for k in [0.5, 2.0, 3.0] {
        add(&format!("claw dmg x{k}"), l, &|u| u.attacks[0].damage *= k);
    }
    for k in [0.5, 1.5] {
        add(&format!("claw speed x{k}"), l, &|u| u.speed *= k);
    }
    add("claw all def +40", l, &|u| {
        u.defenses.melee += 40.0;
        u.defenses.ranged += 40.0;
        u.defenses.special += 40.0;
    });
    add("claw size 2", l, &|u| u.size = 2);
    add("rifle hp x2 dmg x2", m, &|u| {
        u.health *= 2.0;
        u.attacks[0].damage *= 2.0;
    });
    add("rifle hp x3 range 2", m, &|u| {
        u.health *= 3.0;
        u.attacks[0].range = 2.0;
    });
    add("rifle dmg x2 flies", m, &|u| {
        u.attacks[0].damage *= 2.0;
        u.movement = vec![Movement::Fly];
    });
    add("claw hp x2 dmg x2", l, &|u| {
        u.health *= 2.0;
        u.attacks[0].damage *= 2.0;
    });
    add("claw hp x2 speed x1.5", l, &|u| {
        u.health *= 2.0;
        u.speed *= 1.5;
    });
    // The real units, as they are.
    if filter == "units" {
        variants.clear();
        for f in [&terran, &zerg] {
            for u in &f.units {
                if u.cost.total() == 0 || u.supply_provided > 0.0 {
                    continue;
                }
                let mut v = u.clone();
                v.id = format!("lab_{}", u.id);
                v.requires.clear();
                variants.push((format!("{} ({}+{})", u.id, u.cost.matter, u.cost.energy), v));
            }
        }
    }
    let variants: Vec<(String, Unit)> = variants.into_iter().filter(|v| filter.is_empty() || filter == "units" || v.0.contains(&filter)).collect();

    let lab = Faction { faction: FactionInfo { name: "Lab".into(), modeled_on: None }, units: variants.iter().map(|v| v.1.clone()).collect(), buildings: Vec::new() };
    let g = Game::on_demo_map_with(vec![terran, zerg, lab], &[0, 1]);
    let panel: Vec<(&str, Side)> = vec![
        ("bio", army(&g, &[("marine", 12), ("firebat", 4), ("medic", 2)])),
        ("mech", army(&g, &[("vulture", 4), ("siege_tank", 3), ("goliath", 3)])),
        ("ling-hydra", army(&g, &[("zergling", 16), ("hydralisk", 6)])),
        ("muta", army(&g, &[("mutalisk", 8)])),
        ("ultra", army(&g, &[("ultralisk", 3), ("hydralisk", 4)])),
    ];
    println!("{:28} {}", "variant", panel.iter().map(|p| format!("{:>10}", p.0)).collect::<String>());
    let results = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..2 {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= variants.len() {
                    break;
                }
                let (name, u) = &variants[i];
                let kind = g.world.kind_index(&u.id).unwrap();
                let t = std::time::Instant::now();
                let ties: Vec<Option<f64>> = panel.iter().map(|(_, side)| tie(&g, kind, side)).collect();
                let value: f64 = ties.iter().map(|t| t.map_or(0.0, |n| 1.0 / n.max(0.05))).sum::<f64>() / ties.len() as f64;
                let line = format!(
                    "{:28} {} | value {:.4} ({:.0}s)",
                    name,
                    ties.iter().map(|t| t.map_or(format!("{:>10}", "-"), |n| format!("{n:>10.2}"))).collect::<String>(),
                    value,
                    t.elapsed().as_secs_f64()
                );
                println!("{line}");
                results.lock().unwrap().push((i, name.clone(), value, ties));
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|r| r.0);
    println!("\nrelative value (to the first of its family):");
    let mut base = 1.0;
    for (_, name, v, _) in &results {
        if !name.contains(' ') {
            base = *v;
        }
        println!("{:28} {:.2}", name, v / base);
    }
}
