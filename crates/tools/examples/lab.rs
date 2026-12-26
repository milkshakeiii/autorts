//! The pricing lab (exploration, for the scoring work Henry asked for on
//! 2026-12-06): how much a unit's stats are worth in fights.
//!
//! A test unit is fought against a panel of opponent armies on the practice
//! field, both sides run by the tactical layer. For each panel army it finds how
//! many test units it takes to tie; the unit's value is the average of 1/n.
//!
//! `cargo run --release -p autorts-tools --example lab -- [filter]` tries the
//! stat variants whose names contain `filter` (all of them without one);
//! `-- units` tries the real Terran and Zerg units as they are; `-- raises` tries enhanced
//! attacks, buffs, blinks and mana burning against what the points rules say they're worth.

use autorts_bot::fight::{Side, SimUnit, predict};
use autorts_sim::data::{Ability, AttackType, Area, AreaShape, Faction, FactionInfo, Movement, Targets, Unit};
use autorts_sim::test_factions::{TERRAN_TOML, ZERG_TOML};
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

/// The score of `n` packages of test units against an army (a package is so
/// many of each kind, the first kind in front): their share destroyed less
/// ours. `None` when nobody touched anybody.
fn score(g: &Game, pkg: &[(usize, usize)], n: usize, theirs: &Side) -> Option<f64> {
    if n == 0 {
        return Some(-1.0);
    }
    let mut units = Vec::new();
    let mut x = 28;
    for &(kind, per) in pkg {
        let count = n * per;
        units.extend(block(g, kind, count, x, 24, -1));
        let cols = count.div_ceil(10) as i32;
        x -= (cols * (2 * g.world.kinds[kind].radius + 2 * SUB) + TILE - 1) / TILE + 1;
    }
    let mine = Side { units, buildings: Vec::new() };
    let p = predict(g, 1, &mine, theirs, 45, true);
    if p.mine_lost == 0 && p.theirs_lost == 0 {
        return None;
    }
    Some(p.theirs_lost as f64 / p.theirs.max(1) as f64 - p.mine_lost as f64 / p.mine.max(1) as f64)
}

/// How many it takes to tie (fractional), or None if not even MAX_N do.
fn tie(g: &Game, kind: usize, theirs: &Side) -> Option<f64> {
    tie_pkg(g, &[(kind, 1)], theirs)
}

fn tie_pkg(g: &Game, pkg: &[(usize, usize)], theirs: &Side) -> Option<f64> {
    let s = |n: usize| score(g, pkg, n, theirs).unwrap_or(-1.0);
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

/// An ability with whatever research it needs taken off.
fn unlock(a: Ability) -> Ability {
    let mut a = a;
    match &mut a {
        Ability::Build { research, .. }
        | Ability::Gather { research, .. }
        | Ability::Detection { research, .. }
        | Ability::Invisibility { research, .. }
        | Ability::Stim { research, .. }
        | Ability::Heal { research, .. }
        | Ability::Lockdown { research, .. }
        | Ability::DefensiveMatrix { research, .. }
        | Ability::Emp { research, .. }
        | Ability::PoisonCloud { research, .. }
        | Ability::SlowCloud { research, .. }
        | Ability::SpellAttack { research, .. }
        | Ability::Deathtouch { research, .. }
        | Ability::EnhancedAttack { research, .. }
        | Ability::Blink { research, .. }
        | Ability::ManaBurn { research, .. }
        | Ability::Buff { research, .. }
        | Ability::Transform { research, .. } => *research = None,
    }
    a
}

/// The panel of opponent armies.
fn panel(g: &Game) -> Vec<(&'static str, Side)> {
    vec![
        ("bio", army(g, &[("marine", 12), ("firebat", 4), ("medic", 2)])),
        ("mech", army(g, &[("vulture", 4), ("siege_tank", 3), ("goliath", 3)])),
        ("ling-hydra", army(g, &[("zergling", 16), ("hydralisk", 6)])),
        ("muta", army(g, &[("mutalisk", 8)])),
        ("ultra", army(g, &[("ultralisk", 3), ("hydralisk", 4)])),
    ]
}

/// A package's value: the average over the panel of 1/(packages to tie).
fn value(g: &Game, pkg: &[(usize, usize)], panel: &[(&str, Side)]) -> (f64, Vec<Option<f64>>) {
    let ties: Vec<Option<f64>> = panel.iter().map(|(_, side)| tie_pkg(g, pkg, side)).collect();
    (ties.iter().map(|t| t.map_or(0.0, |n| 1.0 / n.max(0.05))).sum::<f64>() / ties.len() as f64, ties)
}

/// Support units: the value a package of fighters gains from one of them.
fn support(terran: Faction, zerg: Faction) {
    let g = Game::on_demo_map_with(vec![terran, zerg], &[0, 1]);
    let panel = panel(&g);
    let k = |id: &str| g.world.kind_index(id).unwrap();
    let cases: Vec<(&str, &str, usize)> = vec![
        ("marine", "medic", 4),
        ("marine", "medic", 8),
        ("marine", "science_vessel", 8),
        ("hydralisk", "queen", 6),
        ("hydralisk", "defiler", 6),
        ("zergling", "defiler", 12),
    ];
    let jobs: Vec<Vec<(usize, usize)>> = cases.iter().flat_map(|&(host, sup, per)| [vec![(k(host), per)], vec![(k(host), per), (k(sup), 1)]]).collect();
    let out = std::sync::Mutex::new(vec![(0.0, Vec::new()); jobs.len()]);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..2 {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= jobs.len() {
                    break;
                }
                let v = value(&g, &jobs[i], &panel);
                out.lock().unwrap()[i] = v;
            });
        }
    });
    let out = out.into_inner().unwrap();
    for (c, (host, sup, per)) in cases.iter().enumerate() {
        let (alone, with) = (&out[2 * c], &out[2 * c + 1]);
        let host_one = alone.0 / *per as f64;
        println!(
            "{per} {host} + 1 {sup}: package {:.4} vs {:.4} without; the {sup} is worth {:.2} {host}s ({:.4})   ties with {:?} without {:?}",
            with.0,
            alone.0,
            (with.0 - alone.0) / host_one,
            with.0 - alone.0,
            with.1.iter().map(|t| t.map(|x| (x * 100.0).round() / 100.0)).collect::<Vec<_>>(),
            alone.1.iter().map(|t| t.map(|x| (x * 100.0).round() / 100.0)).collect::<Vec<_>>()
        );
    }
}

/// Enhanced attacks, buffs, blink and mana burn (2026-12-21): each on uncommon cards without
/// their own abilities, alone and one among five plain ones, against what the points rules
/// make of it. All in shares of the plain unit.
fn raises(terran: Faction, zerg: Faction, only: &str) {
    use autorts_sim::data::Mana;
    use autorts_sim::cards::{Card, Rarity, cards};
    use autorts_sim::points::{Levers, ability_part, unit_combat};
    let hosts: Vec<Unit> = ["beetle1", "toad", "raptor", "triceratops"]
        .iter()
        .map(|c| {
            let mut u = cards().unit(&Card::new(c, "wild", Rarity::Uncommon)).unwrap();
            u.mana = Some(Mana { start: 50.0, max: 100.0, regen: 1.0 });
            u.abilities.clear();
            u
        })
        .collect();
    for u in &hosts {
        println!("{}: {} health, {:.1} a second at range {}, speed {}", u.name, u.health, u.attacks[0].damage / u.attacks[0].cooldown, u.attacks[0].range, u.speed);
    }
    let buff = |on: &str, what: &str| format!("kind = \"buff\"\nname = \"B\"\n{on}\nraises = {{ {what} }}");
    let ally = "on = \"ally\"\nmana_cost = 50\nrange = 5\nduration = 10\ncooldown = 1";
    let area = "on = \"area\"\nmana_cost = 50\nradius = 3\nduration = 8\ncooldown = 1";
    let aura = "on = \"aura\"\nradius = 4";
    let myself = "on = \"self\"\nmana_cost = 50\nduration = 10\ncooldown = 1";
    let paid = |cost: &str| format!("kind = \"enhanced_attack\"\nname = \"P\"\ndamage_percent = 40\n{cost}");
    let life = |p: u32| format!("kind = \"enhanced_attack\"\nname = \"L\"\neffects = [{{ kind = \"lifelink\", percent = {p} }}]");
    let blink = "kind = \"blink\"\nname = \"J\"\nmana_cost = 50\nrange = 4\ncooldown = 5".to_string();
    let burn = "kind = \"mana_burn\"\nname = \"M\"\nmana_cost = 50\nrange = 5\namount = 40\ncooldown = 5".to_string();
    let defenses = "melee_defense = 10, ranged_defense = 10, special_defense = 10";
    let mut cases: Vec<(String, String)> = vec![("plain".into(), String::new())];
    for (n, a) in [("lifelink 20", life(20)), ("lifelink 40", life(40)), ("lifelink 80", life(80)), ("paid 5 mana", paid("mana_cost = 5")), ("paid 10 mana", paid("mana_cost = 10")), ("paid 2 health", paid("health_cost = 2")), ("blink", blink), ("burn", burn)] {
        cases.push((n.into(), a));
    }
    for (n, on) in [("self", myself), ("ally", ally), ("area", area), ("aura", aura)] {
        for (w, what) in [("attack speed 40", "attack_speed_percent = 40"), ("damage 25", "damage_percent = 25"), ("speed 40", "move_speed_percent = 40"), ("defenses 10", defenses), ("range 1", "attack_range = 1"), ("regen 2", "health_regen = 2")] {
            cases.push((format!("{n} {w}"), buff(on, what)));
        }
    }
    let mut units: Vec<(String, Unit, usize, f64)> = Vec::new();
    let l = Levers::standard();
    for (h, host) in hosts.iter().enumerate() {
        for (name, text) in &cases {
            let name = format!("{} {name}", host.sprite);
            if !name.contains(only) && !name.ends_with("plain") {
                continue;
            }
            let mut u = host.clone();
            u.id = format!("lab_{}", units.len());
            let combat = unit_combat(&l, &u) * l.scale;
            let mut priced = 0.0;
            if !text.is_empty() {
                let a: Ability = toml::from_str(text).unwrap();
                let (r, p) = ability_part(&l, &u, &a, combat);
                priced = (r + p) / combat;
                u.abilities.push(a);
            }
            units.push((name, u, h, priced));
        }
    }
    let mut caster = hosts[0].clone();
    caster.id = "lab_caster".into();
    let mut all: Vec<Unit> = units.iter().map(|u| u.1.clone()).collect();
    all.push(caster);
    let lab = Faction { faction: FactionInfo { name: "Lab".into(), modeled_on: None, layout: Default::default(), template: None, template_about: None, team_color: None }, units: all, buildings: Vec::new() };
    let g = Game::on_demo_map_with(vec![terran, zerg, lab], &[0, 1]);
    let usual = panel(&g);
    // (Mana to burn: Beetles that have it, which only the burners meet.)
    let casters = vec![("casters", army(&g, &[("lab_caster", 6)]))];
    let k = |i: usize| g.world.kind_index(&units[i].1.id).unwrap();
    let plain = |i: usize| units.iter().position(|u| u.2 == units[i].2).unwrap();
    // Each alone, and one among three to eight plain ones: one fight's outcome swings a lot,
    // so what's among others is the average of several sizes of army.
    const AMONG: [usize; 6] = [3, 4, 5, 6, 7, 8];
    const EACH: usize = 1 + AMONG.len();
    let jobs: Vec<Vec<(usize, usize)>> = (0..units.len()).flat_map(|i| std::iter::once(vec![(k(i), 1)]).chain(AMONG.map(|n| vec![(k(plain(i)), n), (k(i), 1)]))).collect();
    let out = std::sync::Mutex::new(vec![0.0; jobs.len()]);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).max(1);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= jobs.len() {
                    break;
                }
                let against = if units[i / EACH].0.ends_with("burn") || only == "burn" { &casters } else { &usual };
                let v = value(&g, &jobs[i], against).0;
                out.lock().unwrap()[i] = v;
            });
        }
    });
    let out = out.into_inner().unwrap();
    println!("{:28} {:>8} {:>8} {:>8}", "gain, in plain units", "alone", "among", "priced");
    for (i, u) in units.iter().enumerate() {
        let p = plain(i);
        if i != p {
            // Among others: what the package gains over as many plain ones.
            let among = AMONG.iter().enumerate().map(|(j, n)| (out[EACH * i + 1 + j] / out[EACH * p + 1 + j] - 1.0) * (n + 1) as f64).sum::<f64>() / AMONG.len() as f64;
            println!("{:28} {:>8.2} {:>8.2} {:>8.2}", u.0, out[EACH * i] / out[EACH * p] - 1.0, among, u.3);
        }
    }
}

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default();
    let terran = Faction::parse(TERRAN_TOML).unwrap();
    let zerg = Faction::parse(ZERG_TOML).unwrap();
    if filter == "support" {
        return support(terran, zerg);
    }
    if filter == "raises" {
        return raises(terran, zerg, &std::env::args().nth(2).unwrap_or_default());
    }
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
    for s in ["beetle2", "megabeast"] {
        add(&format!("rifle sprite {s}"), m, &|u| u.sprite = s.into());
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
    for (shape, r, full, label) in [
        (AreaShape::Bounce, 1.5, None, "bounce 1.5"),
        (AreaShape::Line, 0.6, None, "line 0.6"),
        (AreaShape::Cone, 1.0, None, "cone 1"),
        (AreaShape::Splash, 1.25, Some(0.3), "splash 1.25 falling off from 0.3"),
        (AreaShape::Splash, 1.5, Some(0.5), "splash 1.5 falling off from 0.5"),
        (AreaShape::Splash, 1.5, None, "splash 1.5"),
    ] {
        add(&format!("rifle shape {label}"), m, &|u| u.attacks[0].area = Some(Area { shape, radius: r, full_radius: full }));
    }
    for r in [4.0, 7.0, 12.0] {
        add(&format!("rifle immobile range {r}"), m, &|u| {
            u.speed = 0.0;
            u.movement.clear();
            u.attacks[0].range = r;
        });
    }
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
    add("claw sprite beetle2", l, &|u| u.sprite = "beetle2".into());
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
    // Abilities, from the real units, on the rifle (with a mana pool where needed).
    if filter == "abilities" {
        variants.clear();
        let ghost = terran.unit("ghost").unwrap().clone();
        let firebat = terran.unit("firebat").unwrap().clone();
        let vessel = terran.unit("science_vessel").unwrap().clone();
        let queen = zerg.unit("queen").unwrap().clone();
        let defiler = zerg.unit("defiler").unwrap().clone();
        let bc = terran.unit("battlecruiser").unwrap().clone();
        let mut picks: Vec<(String, Ability, Option<autorts_sim::data::Mana>)> = Vec::new();
        for (u, which) in [(&firebat, "stim"), (&ghost, "invisibility"), (&ghost, "lockdown"), (&vessel, "defensive_matrix"), (&vessel, "emp"), (&vessel, "poison_cloud"), (&queen, "slow_cloud"), (&queen, "deathtouch"), (&defiler, "poison_cloud"), (&bc, "spell_attack")] {
            for a in &u.abilities {
                let tag = format!("{a:?}").to_lowercase().replace('_', "");
                if tag.starts_with(&which.replace('_', "")) {
                    picks.push((format!("{} from {}", which, u.id), unlock(a.clone()), u.mana));
                }
            }
        }
        let mut addv = |name: String, u: Unit| {
            let mut u = u;
            u.id = format!("lab_a{}", variants.len());
            variants.push((name, u));
        };
        let mut base = marine.clone();
        base.mana = Some(autorts_sim::data::Mana { start: 200.0, max: 200.0, regen: 0.75 });
        addv("rifle".into(), base.clone());
        for (name, a, _) in picks {
            let mut u = base.clone();
            u.abilities.push(a);
            addv(format!("rifle + {name}"), u);
        }
    }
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
    // Random designs, for fitting: `random N SEED`.
    if filter == "random" {
        variants.clear();
        let n: usize = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(100);
        let mut rng = autorts_sim::rng::Rng::new(std::env::args().nth(3).and_then(|v| v.parse().ok()).unwrap_or(1));
        let mut uni = |lo: f64, hi: f64| lo + (hi - lo) * (rng.below(1_000_000) as f64 / 1_000_000.0);
        for i in 0..n {
            let mut u = marine.clone();
            u.id = format!("lab_r{i}");
            let log = |x: f64| x;
            u.health = (uni(25f64.ln(), 400f64.ln())).exp();
            let melee = uni(0.0, 1.0) < 0.3;
            let a = &mut u.attacks[0];
            a.damage = (uni(3f64.ln(), 50f64.ln())).exp();
            a.cooldown = (uni(0.3f64.ln(), 2.5f64.ln())).exp();
            a.range = if melee { 0.5 } else { uni(1.5, 9.0) };
            a.kind = if melee { AttackType::Melee } else if uni(0.0, 1.0) < 0.25 { AttackType::Special } else { AttackType::Ranged };
            let t = uni(0.0, 1.0);
            a.targets = if t < 0.4 { Targets::Ground } else if t < 0.85 || melee { Targets::Both } else { Targets::Air };
            if uni(0.0, 1.0) < 0.2 {
                a.area = Some(Area { shape: AreaShape::Splash, radius: uni(0.3, 1.5), full_radius: None });
            }
            if !melee && a.range >= 4.0 && uni(0.0, 1.0) < 0.12 {
                a.min_range = uni(1.0, 3.0);
            }
            let _ = log;
            u.speed = uni(1.5, 6.0);
            u.defenses.melee = uni(0.0, 50.0).round();
            u.defenses.ranged = uni(0.0, 50.0).round();
            u.defenses.special = uni(0.0, 50.0).round();
            if uni(0.0, 1.0) < 0.2 {
                u.movement = vec![Movement::Fly];
            }
            u.sprite = ["beetle1", "beetle2", "megabeast"][uni(0.0, 2.99) as usize].into();
            u.sight = uni(5.0, 11.0).round();
            u.health_regen = if uni(0.0, 1.0) < 0.3 { uni(0.1, 2.0) } else { 0.0 };
            let a = &u.attacks[0];
            let name = format!(
                "csv,{:.1},{:.2},{:.3},{:.2},{:?},{:?},{:.2},{:.2},{:.2},{},{},{},{},{},{},{:.2}",
                u.health,
                a.damage,
                a.cooldown,
                a.range,
                a.kind,
                a.targets,
                a.area.map_or(0.0, |x| x.radius),
                a.min_range,
                u.speed,
                u.defenses.melee,
                u.defenses.ranged,
                u.defenses.special,
                u.movement.contains(&Movement::Fly) as u8,
                autorts_sim::art::form(&u.sprite, u.movement.contains(&Movement::Fly)).radius,
                u.sight,
                u.health_regen
            );
            variants.push((name, u));
        }
    }
    let variants: Vec<(String, Unit)> = variants.into_iter().filter(|v| filter.is_empty() || ["units", "random", "abilities"].contains(&filter.as_str()) || v.0.contains(&filter)).collect();

    let lab = Faction { faction: FactionInfo { name: "Lab".into(), modeled_on: None, layout: Default::default(), template: None, template_about: None, team_color: None }, units: variants.iter().map(|v| v.1.clone()).collect(), buildings: Vec::new() };
    let g = Game::on_demo_map_with(vec![terran, zerg, lab], &[0, 1]);
    let panel = panel(&g);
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
                if name.starts_with("csv,") {
                    println!("{},{:.6},{}", name, value, ties.iter().map(|t| t.map_or("".to_string(), |n| format!("{n:.3}"))).collect::<Vec<_>>().join(","));
                    results.lock().unwrap().push((i, name.clone(), value, ties));
                    continue;
                }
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
