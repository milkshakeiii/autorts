//! Checks of the combat rules and every ability, one at a time, on small flat fields.

use crate::combat::{CastTarget, Target};
use crate::data::{AttackType, Mana, Stat};
use crate::fights::{flat_game, game_changed, game_on, place, run};
use crate::game::{Game, Refusal};
use crate::terrain::{Pos, TILE};
use crate::world::TICKS_PER_SECOND;

const T: u32 = TICKS_PER_SECOND;

fn steps(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step();
    }
}

/// Casts, and plays on until the cast takes effect (each ability is cast since
/// 2026-12-20: its user stands still to an animation's frame first).
fn cast(g: &mut Game, id: u32, name: &str, target: CastTarget) -> Result<(), Refusal> {
    g.cast(id, name, target)?;
    while g.fighter(id).is_some_and(|f| f.casting.is_some()) {
        g.step();
    }
    Ok(())
}

fn hp(g: &Game, id: u32) -> i64 {
    g.fighter(id).map_or(0, |f| f.hp)
}

fn mana(g: &Game, id: u32) -> i64 {
    g.fighter(id).map_or(0, |f| f.mana)
}

fn alive(g: &Game, id: u32) -> bool {
    g.world.unit(id).is_some()
}

fn research(g: &mut Game, player: u8, id: &str) {
    g.players[player as usize - 1].research.insert(id.to_string(), 1);
}

fn one(g: &mut Game, owner: u8, kind: &str, at: (i32, i32)) -> u32 {
    place(g, owner, kind, 1, at)[0]
}

#[test]
fn defenses_block_a_percentage_of_each_attack_type() {
    let mut g = flat_game(20, 10);
    g.step();
    // A Zergling blocks 0% of melee and ranged and 20% of special.
    let z = one(&mut g, 2, "zergling", (5, 5));
    for (kind, lost) in [(AttackType::Melee, 10_000), (AttackType::Ranged, 10_000), (AttackType::Special, 8_000)] {
        let before = hp(&g, z);
        g.deal(None, Target::Unit(z), kind, 10_000, &[]);
        assert_eq!(before - hp(&g, z), lost, "{kind:?}");
    }
    // Buildings: 0% melee, 50% ranged, 25% special.
    let k = g.building_kind_index(1, "hatchery").unwrap();
    let b = g.add_building(k, 2, 10, 3, true);
    let full = g.building(b).unwrap().hp;
    g.deal(None, Target::Building(b), AttackType::Ranged, 10_000, &[]);
    assert_eq!(full - g.building(b).unwrap().hp, 5_000);
}

#[test]
fn ground_only_and_air_only_attacks_keep_to_their_targets() {
    let mut g = flat_game(24, 12);
    let v = one(&mut g, 1, "vulture", (5, 5));
    let m = one(&mut g, 2, "mutalisk", (8, 5));
    g.order_hold(&[m]);
    steps(&mut g, 3 * T);
    assert_eq!(hp(&g, m), g.max_hp(g.world.unit(m).unwrap().kind), "a Vulture can't shoot fliers");
    // A Missile Turret shoots the Mutalisk but not a Zergling.
    let k = g.building_kind_index(0, "missile_turret").unwrap();
    g.add_building(k, 1, 11, 3, true);
    let z = one(&mut g, 2, "zergling", (12, 7));
    g.order_hold(&[z]);
    g.world.despawn(v);
    steps(&mut g, 5 * T);
    assert!(!alive(&g, m), "the turret shoots down the Mutalisk");
    assert_eq!(hp(&g, z), g.max_hp(g.world.unit(z).unwrap().kind));
}

#[test]
fn a_sieged_tank_cant_hit_inside_its_minimum_range() {
    let mut g = flat_game(24, 12);
    one(&mut g, 1, "siege_tank_sieged", (5, 5));
    let near = one(&mut g, 2, "zergling", (7, 5));
    let far = one(&mut g, 2, "zergling", (14, 5));
    g.order_hold(&[near, far]);
    steps(&mut g, 4 * T);
    assert!(alive(&g, near) && hp(&g, near) == g.max_hp(g.world.unit(near).unwrap().kind), "too close to hit");
    assert!(!alive(&g, far), "70 special damage kills a Zergling");
}

#[test]
fn a_unit_with_two_attacks_uses_the_one_that_fits() {
    let mut g = flat_game(24, 12);
    let gol = one(&mut g, 1, "goliath", (5, 5));
    let ling = one(&mut g, 2, "zergling", (9, 5));
    let muta = one(&mut g, 2, "mutalisk", (9, 7));
    g.order_hold(&[ling, muta]);
    g.step();
    g.order_attack(&[gol], Target::Unit(muta));
    // The air attack: 20 special, Mutalisks block 20%. It lands once the Goliath's
    // animation gets there (Henry, 2026-12-10: attack timing from the art).
    let k = g.world.unit(muta).unwrap().kind;
    for _ in 0..T {
        if hp(&g, muta) < g.max_hp(k) {
            break;
        }
        steps(&mut g, 1);
    }
    assert_eq!(g.max_hp(k) - hp(&g, muta), 16_000);
    g.order_attack(&[gol], Target::Unit(ling));
    steps(&mut g, T);
    let k = g.world.unit(ling).unwrap().kind;
    let lost = g.max_hp(k) - hp(&g, ling);
    assert!(lost > 0 && (lost % 12_000 < 500 || lost % 12_000 > 11_500), "the ground attack: 12 ranged; lost {lost}");
}

#[test]
fn splash_falls_off_in_rings() {
    // A sieged tank: 70 special (Hydralisks block 10%, so 63), full damage within
    // 0.3 tiles (9.6 px), half out to about 24.8 px, a quarter out to 40 px.
    let mut g = flat_game(30, 12);
    let tank = one(&mut g, 1, "siege_tank_sieged", (4, 5));
    let k = g.world.kind_index("hydralisk").unwrap();
    // The circle these numbers were worked out for (since 2026-12-11 a Hydralisk's is its
    // sprite's, and wider): with it, the four stand apart.
    g.world.kinds[k].radius = 11 * crate::terrain::SUB;
    let c = Pos::tile_center(14, 5);
    let px = crate::terrain::SUB;
    // Centres 0, 22, 50 and 60 px from the target: gaps of 0, 11, 39 and 49 px.
    let hs: Vec<u32> = [0, 22, 50, 60].iter().map(|&dx| g.spawn_unit(2, k, Pos::new(c.x + dx * px, c.y))).collect();
    g.order_hold(&hs);
    g.step();
    g.order_attack(&[tank], Target::Unit(hs[0]));
    for _ in 0..T {
        g.step();
        if !g.shots.is_empty() { break; }
    }
    assert_eq!(g.shots.len(), 1);
    let missile = &g.shots[0];
    assert_eq!(missile.projectile, "spire_missile");
    assert_eq!(missile.arrives - missile.launched, 22);
    let at = missile.arrives;
    while g.world.tick < at {
        g.step();
        assert!(hs.iter().all(|&h| hp(&g, h) == 80_000));
    }
    g.step();
    assert!(g.shots.is_empty());
    let lost: Vec<i64> = hs.iter().map(|&h| 80_000 - hp(&g, h)).collect();
    assert_eq!(lost, vec![63_000, 31_500, 15_750, 0]);
}

#[test]
fn lurker_spines_hit_a_line_and_mutalisk_glaives_bounce() {
    let mut g = flat_game(30, 12);
    let l = one(&mut g, 2, "lurker_burrowed", (4, 5));
    let line: Vec<u32> = (0..3).map(|i| one(&mut g, 1, "marine", (7 + i, 5))).collect();
    let off = one(&mut g, 1, "marine", (7, 8));
    let _ = l;
    for _ in 0..T {
        g.step();
        if line.iter().any(|&m| hp(&g, m) < 40_000) {
            break;
        }
    }
    for &m in &line {
        assert_eq!(hp(&g, m), 40_000 - 16_000, "20 special, Marines block 20%");
    }
    assert_eq!(hp(&g, off), 40_000);

    // 9, then 3, then 1, before defenses (Marines block 20% of special).
    let mut g = flat_game(30, 12);
    let muta = one(&mut g, 2, "mutalisk", (4, 5));
    let ms: Vec<u32> = (0..3).map(|i| one(&mut g, 1, "marine", (6 + i, 5))).collect();
    g.step();
    g.order_attack(&[muta], Target::Unit(ms[0]));
    g.order_hold(&ms);
    for &m in &ms {
        g.fighters.get_mut(&m).unwrap().cooldowns = vec![999];
    }
    for _ in 0..T {
        g.step();
        if hp(&g, ms[0]) < 40_000 {
            break;
        }
    }
    let mut lost: Vec<i64> = ms.iter().map(|&m| 40_000 - hp(&g, m)).collect();
    lost.sort();
    assert_eq!(lost, vec![800, 2_400, 7_200]);
}

#[test]
fn zerg_units_regenerate_and_casters_gain_mana() {
    let mut g = flat_game(30, 10);
    let z = one(&mut g, 2, "zergling", (3, 5));
    let m = one(&mut g, 1, "marine", (20, 5));
    let medic = one(&mut g, 1, "medic", (24, 5));
    g.fighters.get_mut(&z).unwrap().hp = 10_000;
    g.fighters.get_mut(&m).unwrap().hp = 10_000;
    g.order_hold(&[z, m]);
    steps(&mut g, 10 * T);
    assert!((13_600..=13_800).contains(&hp(&g, z)), "0.37 a second: {}", hp(&g, z));
    // The Medic walks over and heals 12 a second, 1 mana for 2 health; it started
    // with 50 mana and gains 0.75 a second.
    assert_eq!(hp(&g, m), 40_000, "a Medic heals the Marine");
    let spent = 50_000 + 31 * 10 * T as i64 - mana(&g, medic);
    assert!((14_500..=15_500).contains(&spent), "spent {spent} mana on 30 health");
}

#[test]
fn poison_hurts_over_time_and_plague_cant_kill() {
    let mut g = flat_game(30, 12);
    let h = one(&mut g, 2, "hydralisk", (4, 5));
    let m = one(&mut g, 1, "marine", (8, 5));
    g.order_hold(&[m]);
    g.fighters.get_mut(&m).unwrap().cooldowns = vec![9_999];
    g.order_attack(&[h], Target::Unit(m));
    for _ in 0..T {
        g.step();
        if hp(&g, m) < 40_000 {
            break;
        }
    }
    g.order_stop_units(&[h]);
    g.order_move_units(&[h], Pos::tile_center(25, 9));
    let after_hit = hp(&g, m);
    steps(&mut g, 3 * T);
    assert!((after_hit - hp(&g, m) - 6_000).abs() <= 300, "6 poison damage over 3 s: lost {}", after_hit - hp(&g, m));

    // Plague: 300 over 25 s, but it leaves 1 health.
    let mut g = flat_game(30, 12);
    let d = one(&mut g, 2, "defiler", (4, 5));
    let ms = place(&mut g, 1, "marine", 4, (9, 5));
    g.order_hold(&ms);
    for &m in &ms {
        g.fighters.get_mut(&m).unwrap().cooldowns = vec![9_999_999];
    }
    g.fighters.get_mut(&d).unwrap().mana = 200_000;
    g.step();
    g.cast(d, "Plague", CastTarget::Unit(ms[0])).unwrap();
    steps(&mut g, 26 * T);
    for &m in &ms {
        assert_eq!(hp(&g, m), 1_000);
    }
    // Irradiate can kill.
    let mut g = flat_game(30, 12);
    let v = one(&mut g, 1, "science_vessel", (4, 5));
    let z = one(&mut g, 2, "ultralisk", (9, 5));
    g.order_hold(&[z]);
    research(&mut g, 1, "irradiate");
    g.fighters.get_mut(&v).unwrap().mana = 200_000;
    g.fighters.get_mut(&z).unwrap().hp = 100_000;
    g.step();
    g.cast(v, "Irradiate", CastTarget::Unit(z)).unwrap();
    steps(&mut g, 23 * T);
    assert!(!alive(&g, z));
}

#[test]
fn ensnare_and_acid_slow_units() {
    let mut g = flat_game(40, 12);
    let q = one(&mut g, 2, "queen", (4, 5));
    let ms = place(&mut g, 1, "marine", 2, (10, 5));
    g.order_hold(&ms);
    g.fighters.get_mut(&q).unwrap().mana = 200_000;
    g.step();
    cast(&mut g, q, "Ensnare", CastTarget::Point(Pos::tile_center(10, 5))).unwrap();
    assert!(g.fighter(ms[0]).unwrap().slow.is_some());
    // The Marine on the east side walks away east.
    let mover = *ms.iter().max_by_key(|&&m| g.world.unit(m).unwrap().pos.x).unwrap();
    let start = g.world.unit(mover).unwrap().pos;
    g.order_move_units(&[mover], Pos::tile_center(35, 5));
    steps(&mut g, 2 * T);
    let slowed = g.world.unit(mover).unwrap().pos.dist(start);
    // 2.98 tiles a second, halved.
    let expected = 2.98 * 2.0 * 0.5 * TILE as f64;
    assert!((slowed as f64 - expected).abs() < 0.15 * TILE as f64, "moved {} tiles", slowed as f64 / TILE as f64);
}

#[test]
fn stim_costs_health_and_speeds_up_attacks_and_moves() {
    let mut g = flat_game(40, 12);
    let f = one(&mut g, 1, "firebat", (5, 5));
    let full = hp(&g, f);
    cast(&mut g, f, "Stim", CastTarget::Myself).unwrap();
    assert_eq!(full - hp(&g, f), 20_000);
    let start = g.world.unit(f).unwrap().pos;
    g.order_move_units(&[f], Pos::tile_center(35, 5));
    steps(&mut g, 2 * T);
    let moved = g.world.unit(f).unwrap().pos.dist(start) as f64 / TILE as f64;
    assert!((moved - 2.98 * 2.0 * 1.5).abs() < 0.3, "stimmed: {moved} tiles in 2 s");
    // Can't stim to death.
    g.fighters.get_mut(&f).unwrap().hp = 15_000;
    assert_eq!(g.cast(f, "Stim", CastTarget::Myself), Err(Refusal::NotEnoughHealth));
}

#[test]
fn invisibility_hides_until_it_runs_out_or_the_unit_attacks() {
    // The Wraith's Cloak: 25 mana, 30 s. It holds 6 tiles from an idle Hydralisk,
    // out of its own range, so it doesn't attack. (With the circles these were worked out
    // for: since 2026-12-11 a Wraith's is its sprite's, too wide to be both out of its range
    // and in the Hydralisk's sight.)
    let mut g = flat_game(30, 12);
    let wk = g.world.kind_index("wraith").unwrap();
    let hk = g.world.kind_index("hydralisk").unwrap();
    (g.world.kinds[wk].radius, g.world.kinds[hk].radius) = (16 * crate::terrain::SUB, 11 * crate::terrain::SUB);
    let w = one(&mut g, 1, "wraith", (6, 5));
    g.order_hold(&[w]);
    let before = mana(&g, w);
    cast(&mut g, w, "Cloak", CastTarget::Myself).unwrap();
    // 25 spent, less what came back while it cast.
    assert!((0..1_000).contains(&(mana(&g, w) - (before - 25_000))), "{}", mana(&g, w));
    // (The Hydralisk comes once it's cloaked: one that saw it cloaking would close in,
    // and the Wraith would fight back.)
    one(&mut g, 2, "hydralisk", (12, 5));
    let full = hp(&g, w);
    steps(&mut g, 5 * T);
    assert_eq!(hp(&g, w), full, "the Hydralisk can't see it");
    steps(&mut g, 25 * T);
    assert!(!g.invisible(w), "it lasts 30 s");
    steps(&mut g, 3 * T);
    assert!(hp(&g, w) < full, "and then it's shot");

    // Attacking breaks it at once.
    let mut g = flat_game(30, 12);
    let w = one(&mut g, 1, "wraith", (6, 5));
    let h = one(&mut g, 2, "hydralisk", (10, 5));
    g.order_hold(&[h]);
    g.order_hold(&[w]);
    cast(&mut g, w, "Cloak", CastTarget::Myself).unwrap();
    g.order_attack(&[w], Target::Unit(h));
    steps(&mut g, T);
    assert!(!g.invisible(w));

    // An Overlord nearby detects it.
    let mut g = flat_game(30, 12);
    let w = one(&mut g, 1, "wraith", (6, 5));
    one(&mut g, 2, "hydralisk", (10, 5));
    one(&mut g, 2, "overlord", (10, 7));
    g.order_move_units(&[w], Pos::tile_center(7, 5));
    cast(&mut g, w, "Cloak", CastTarget::Myself).unwrap();
    let full = hp(&g, w);
    steps(&mut g, 2 * T);
    assert!(hp(&g, w) < full);
}

#[test]
fn invisibility_can_be_free_last_until_attacking_and_need_research() {
    // The Zergling's copy is named "Burrow" in the data.
    let mut g = flat_game(30, 12);
    let z = one(&mut g, 2, "zergling", (9, 5));
    let m = one(&mut g, 1, "marine", (5, 5));
    g.order_hold(&[m]);
    assert_eq!(g.cast(z, "Burrow", CastTarget::Myself), Err(Refusal::NeedsResearch("burrow".into())));
    research(&mut g, 2, "burrow");
    cast(&mut g, z, "Burrow", CastTarget::Myself).unwrap();
    g.order_hold(&[z]);
    // (The Marine may get a shot in while it burrows, and an attack it had under way
    // still lands.)
    steps(&mut g, T);
    let burrowed = hp(&g, z);
    steps(&mut g, 3 * T);
    assert!(hp(&g, z) >= burrowed, "the Marine can't see it");
    assert!(g.invisible(z), "and it lasts");
    // It attacks, and is seen.
    g.order_attack(&[z], Target::Unit(m));
    steps(&mut g, 5 * T);
    assert!(!g.invisible(z));
    assert!(hp(&g, z) < burrowed);
}

#[test]
fn transformations_take_time_cost_and_prerequisites() {
    // Siege Mode: 1.26 s, free.
    let mut g = flat_game(30, 12);
    let t = one(&mut g, 1, "siege_tank", (5, 5));
    g.cast(t, "Siege Mode", CastTarget::Myself).unwrap();
    assert!(g.fighter(t).unwrap().morph.is_some());
    steps(&mut g, 31);
    assert_eq!(g.world.kinds[g.world.unit(t).unwrap().kind].id, "siege_tank_sieged");
    // Having just transformed, it has to wait out the 3 s cooldown to switch back.
    assert_eq!(g.transform(t, "siege_tank"), Err(Refusal::CoolingDown));
    steps(&mut g, 3 * T);
    g.transform(t, "siege_tank").unwrap();
    steps(&mut g, 31);
    assert_eq!(g.world.kinds[g.world.unit(t).unwrap().kind].id, "siege_tank");

    // Lurker Aspect: needs the research and a Lair, costs the Lurker's 110/40,
    // and takes its 25.2 s.
    let mut g = flat_game(30, 12);
    g.players[1].matter_milli = 1_000_000;
    g.players[1].energy_milli = 1_000_000;
    let h = one(&mut g, 2, "hydralisk", (5, 5));
    assert_eq!(g.cast(h, "Lurker Aspect", CastTarget::Myself), Err(Refusal::NeedsResearch("lurker_aspect".into())));
    research(&mut g, 2, "lurker_aspect");
    assert!(matches!(g.cast(h, "Lurker Aspect", CastTarget::Myself), Err(Refusal::Missing(_))));
    let lair = g.building_kind_index(1, "lair").unwrap();
    g.add_building(lair, 2, 20, 2, true);
    let supply = g.players[1].supply_used2;
    g.cast(h, "Lurker Aspect", CastTarget::Myself).unwrap();
    assert_eq!((g.players[1].matter_milli, g.players[1].energy_milli), (890_000, 960_000));
    assert_eq!(g.players[1].supply_used2, supply + 2, "a Lurker takes 2 supply to a Hydralisk's 1");
    steps(&mut g, 25 * T);
    assert_eq!(g.world.kinds[g.world.unit(h).unwrap().kind].id, "hydralisk");
    steps(&mut g, T);
    assert_eq!(g.world.kinds[g.world.unit(h).unwrap().kind].id, "lurker");
    // A Mutalisk can become either a Guardian or a Devourer.
    let spire = g.building_kind_index(1, "greater_spire").unwrap();
    g.add_building(spire, 2, 20, 6, true);
    let m = one(&mut g, 2, "mutalisk", (8, 8));
    g.transform(m, "devourer").unwrap();
    steps(&mut g, 26 * T);
    assert_eq!(g.world.kinds[g.world.unit(m).unwrap().kind].id, "devourer");
}

/// A unit switches form whichever copy of its team it belongs to. When a team
/// meets itself each player has a copy of it, and the form a unit was told to
/// take was looked up by its id alone: the first copy's, which no unit of the
/// second copy turns into. Player 2's units never switched.
#[test]
fn a_unit_of_either_copy_of_a_team_switches_form() {
    use crate::data::{Faction, RULES_TOML, Rules};
    use crate::test_factions::TERRAN_TOML;
    use crate::game::MapResources;
    use crate::map::Map;
    let terran = Faction::parse(TERRAN_TOML).unwrap();
    let field = vec![".".repeat(30); 12].join("\n");
    let mut g = Game::new(Map::parse(&field).unwrap(), MapResources { matter_per_patch: 0, energy_per_node: 0 }, Rules::parse(RULES_TOML).unwrap(), vec![terran.clone(), terran], &[0, 1]);
    let tanks = [1u8, 2].map(|player| {
        let kind = g.unit_kind_index(g.player(player).faction, "siege_tank").unwrap();
        g.spawn_unit(player, kind, Pos::tile_center(10 * player as i32, 5))
    });
    assert_ne!(g.world.unit(tanks[0]).unwrap().kind, g.world.unit(tanks[1]).unwrap().kind, "each player's tank is its own copy's");
    for t in tanks {
        g.transform(t, "siege_tank_sieged").unwrap();
    }
    steps(&mut g, 31);
    for (t, player) in tanks.into_iter().zip([1u8, 2]) {
        let kind = g.world.unit(t).unwrap().kind;
        assert_eq!(g.world.kinds[kind].id, "siege_tank_sieged", "player {player}'s");
        assert_eq!(g.units[kind].faction, g.player(player).faction, "player {player}'s, and of its own copy");
    }
    // And back.
    steps(&mut g, 3 * T);
    for t in tanks {
        g.transform(t, "siege_tank").unwrap();
    }
    steps(&mut g, 31);
    for t in tanks {
        assert_eq!(g.world.kinds[g.world.unit(t).unwrap().kind].id, "siege_tank");
    }
    // A form that isn't one of the unit's own is still refused.
    assert_eq!(g.transform(tanks[1], "marine"), Err(Refusal::NoSuchAbility));
    assert_eq!(g.transform(tanks[1], "no such thing"), Err(Refusal::NoSuchAbility));
}

#[test]
fn spawn_broodling_takes_a_share_of_max_health_and_its_broodlings_time_out() {
    let mut g = flat_game(30, 12);
    let q = one(&mut g, 2, "queen", (4, 5));
    let m = one(&mut g, 1, "marine", (10, 5));
    let w = one(&mut g, 1, "wraith", (10, 8));
    g.order_hold(&[m, w]);
    g.fighters.get_mut(&m).unwrap().cooldowns = vec![9_999_999];
    g.fighters.get_mut(&w).unwrap().cooldowns = vec![9_999_999, 9_999_999];
    g.fighters.get_mut(&q).unwrap().mana = 200_000;
    g.step();
    assert_eq!(g.cast(q, "Spawn Broodling", CastTarget::Unit(m)), Err(Refusal::NeedsResearch("spawn_broodling".into())));
    research(&mut g, 2, "spawn_broodling");
    assert_eq!(g.cast(q, "Spawn Broodling", CastTarget::Unit(w)), Err(Refusal::BadTarget), "ground units only");
    cast(&mut g, q, "Spawn Broodling", CastTarget::Unit(m)).unwrap();
    // 50% of the Marine's 40 is 20 special damage; Marines block 20% of special.
    assert_eq!(hp(&g, m), 40_000 - 16_000);
    let brood = g.world.kind_index("broodling").unwrap();
    let count = |g: &Game| g.world.units.iter().filter(|u| u.kind == brood).count();
    assert_eq!(count(&g), 2);
    g.world.despawn(w);
    g.world.despawn(m);
    steps(&mut g, 30 * T);
    assert_eq!(count(&g), 0, "Broodlings live 30 s");
}

#[test]
fn defensive_matrix_emp_lockdown_and_yamato() {
    let mut g = flat_game(40, 16);
    let v = one(&mut g, 1, "science_vessel", (5, 5));
    let m = one(&mut g, 1, "marine", (6, 7));
    g.fighters.get_mut(&v).unwrap().mana = 200_000;
    cast(&mut g, v, "Defensive Matrix", CastTarget::Unit(m)).unwrap();
    g.deal(None, Target::Unit(m), AttackType::Ranged, 200_000, &[]);
    assert_eq!(hp(&g, m), 40_000, "the matrix takes the first 250");
    g.deal(None, Target::Unit(m), AttackType::Ranged, 60_000, &[]);
    assert_eq!(hp(&g, m), 30_000);

    // EMP drains mana in its radius (needs research).
    let q = one(&mut g, 2, "queen", (12, 5));
    let far = one(&mut g, 2, "queen", (12, 14));
    g.order_hold(&[q, far]);
    research(&mut g, 1, "emp");
    g.fighters.get_mut(&v).unwrap().mana = 200_000;
    steps(&mut g, 4);
    cast(&mut g, v, "EMP", CastTarget::Unit(q)).unwrap();
    assert_eq!(mana(&g, q), 0);
    assert!(mana(&g, far) > 0);

    // Lockdown (condition: big units) freezes a Guardian, not a Mutalisk.
    let mut g = flat_game(40, 16);
    let gh = one(&mut g, 1, "ghost", (5, 5));
    let guardian = one(&mut g, 2, "guardian", (10, 5));
    let muta = one(&mut g, 2, "mutalisk", (10, 8));
    research(&mut g, 1, "lockdown");
    g.fighters.get_mut(&gh).unwrap().mana = 200_000;
    g.order_hold(&[gh, guardian, muta]);
    g.step();
    assert_eq!(g.cast(gh, "Lockdown", CastTarget::Unit(muta)), Err(Refusal::BadTarget));
    cast(&mut g, gh, "Lockdown", CastTarget::Unit(guardian)).unwrap();
    g.order_move_units(&[guardian], Pos::tile_center(30, 5));
    let at = g.world.unit(guardian).unwrap().pos;
    g.world.despawn(gh);
    g.world.despawn(muta);
    let m = one(&mut g, 1, "marine", (13, 12));
    g.order_hold(&[m]);
    steps(&mut g, 5 * T);
    assert_eq!(g.world.unit(guardian).unwrap().pos, at, "locked down: it can't move");
    assert_eq!(hp(&g, m), 40_000, "or attack");

    // Yamato: 260 special, against a Battlecruiser's 30%.
    let mut g = flat_game(40, 16);
    let bc = one(&mut g, 1, "battlecruiser", (5, 5));
    let ultra = one(&mut g, 2, "ultralisk", (12, 5));
    g.order_hold(&[bc, ultra]);
    g.fighters.get_mut(&bc).unwrap().mana = 200_000;
    g.step();
    let ultra_hp = hp(&g, ultra);
    cast(&mut g, bc, "Yamato", CastTarget::Unit(ultra)).unwrap();
    assert_eq!(ultra_hp - hp(&g, ultra), 234_000, "260 less the Ultralisk's 10% special defense");
}

#[test]
fn a_spell_out_of_range_walks_into_range_first() {
    let mut g = flat_game(40, 16);
    let q = one(&mut g, 2, "queen", (4, 5));
    let ms = place(&mut g, 1, "marine", 3, (25, 5));
    // An Overlord to see them by.
    one(&mut g, 2, "overlord", (22, 8));
    g.order_hold(&ms);
    g.fighters.get_mut(&q).unwrap().mana = 200_000;
    g.step();
    g.cast(q, "Ensnare", CastTarget::Unit(ms[0])).unwrap();
    assert!(g.fighter(ms[0]).unwrap().slow.is_none());
    steps(&mut g, 4 * T);
    assert!(g.fighter(ms[0]).unwrap().slow.is_some());
}

/// Henry, 2026-12-09: "i don't think we want to allow people to change the
/// range of melee attacks": range research doesn't lengthen melee.
#[test]
fn range_research_doesnt_lengthen_melee() {
    let mut g = flat_game(30, 12);
    let z = one(&mut g, 2, "zergling", (5, 5));
    let k = g.world.unit(z).unwrap().kind;
    g.combat_kinds[k].research.push(("long_claws".into(), Stat::Range, 2.0));
    let a = g.combat_kinds[k].attacks[0].clone();
    let before = g.attack_range(2, k, &a);
    research(&mut g, 2, "long_claws");
    assert_eq!(g.attack_range(2, k, &a), before);
}

/// Points draft 5: research takes a defense no higher than the most a defense
/// can be, so nothing is ever out of an attack's reach altogether. (Four
/// researches of 25 each made a unit nothing could hurt.)
#[test]
fn research_takes_defenses_no_higher_than_the_most() {
    let mut g = flat_game(30, 12);
    let z = one(&mut g, 2, "zergling", (5, 5));
    let k = g.world.unit(z).unwrap().kind;
    for id in ["plate_1", "plate_2", "plate_3", "plate_4"] {
        g.combat_kinds[k].research.push((id.into(), Stat::Defense, 25.0));
        research(&mut g, 2, id);
    }
    let most = (crate::data::MOST_DEFENSE * 10.0).round() as i64;
    assert_eq!(g.unit_defenses(z, 2, k), [most; 3]);
    // So a hit still takes a tenth of what it would.
    let before = hp(&g, z);
    g.deal(None, Target::Unit(z), AttackType::Ranged, 10_000, &[]);
    assert_eq!(before - hp(&g, z), 10_000 * (1000 - most) / 1000);
}

/// Points draft 5: research takes an attack no further than the furthest an
/// attack can reach.
#[test]
fn research_takes_range_no_further_than_the_most() {
    let mut g = flat_game(30, 12);
    let m = one(&mut g, 1, "marine", (5, 5));
    let k = g.world.unit(m).unwrap().kind;
    let a = g.combat_kinds[k].attacks[0].clone();
    g.combat_kinds[k].research.push(("far_sight".into(), Stat::Range, 50.0));
    research(&mut g, 1, "far_sight");
    assert_eq!(g.attack_range(1, k, &a), (crate::data::MOST_RANGE * TILE as f64) as i64);
}

#[test]
fn research_raises_damage_range_and_speed() {
    let mut g = flat_game(30, 12);
    let m = one(&mut g, 1, "marine", (5, 5));
    let k = g.world.unit(m).unwrap().kind;
    let a = g.combat_kinds[k].attacks[0].clone();
    assert_eq!(g.attack_range(1, k, &a), 4 * TILE as i64);
    research(&mut g, 1, "u238_shells");
    assert_eq!(g.attack_range(1, k, &a), 5 * TILE as i64);
    g.players[0].research.insert("infantry_weapons".into(), 2);
    let z = one(&mut g, 2, "zergling", (9, 5));
    g.order_hold(&[z]);
    g.order_attack(&[m], Target::Unit(z));
    for _ in 0..T {
        g.step();
        if hp(&g, z) < 35_000 {
            break;
        }
    }
    assert_eq!(hp(&g, z), 35_000 - 8_000, "6 + 2 levels of 1");
}

#[test]
fn low_ground_cant_see_up_onto_high_ground() {
    let text = "\
....................
....................
....................
.........'''''''''''
.........'''''''''''
.........'''''''''''
....................
";
    let mut g = game_on(text);
    let m = one(&mut g, 1, "marine", (8, 1));
    let z = one(&mut g, 2, "zergling", (11, 4));
    g.order_hold(&[m, z]);
    steps(&mut g, 2 * T);
    assert!(!g.visible(1, 11, 4), "the Marine can't see up the cliff");
    assert!(g.visible(2, 8, 1), "the Zergling sees down");
    assert_eq!(hp(&g, z), 35_000, "and so the Marine can't shoot it");
    // An Overlord's sight lets the Zerg's side see it all; the Marine's side gets a
    // flier of its own.
    one(&mut g, 1, "wraith", (11, 1));
    steps(&mut g, 2 * T);
    assert!(g.visible(1, 11, 4));
    assert!(hp(&g, z) < 35_000);
}

#[test]
fn dead_units_free_their_supply_and_a_player_with_no_buildings_loses() {
    let mut g = Game::demo();
    g.step();
    let used = g.players[1].supply_used2;
    let drone = g.world.units.iter().find(|u| u.owner == 2 && g.world.kinds[u.kind].id == "drone").unwrap().id;
    g.deal(None, Target::Unit(drone), AttackType::Melee, 1_000_000, &[]);
    g.step();
    assert!(!alive(&g, drone));
    assert_eq!(g.players[1].supply_used2, used - 2);
    assert_eq!(g.winner(), None);
    let ids: Vec<u32> = g.buildings.iter().filter(|b| b.owner == 2).map(|b| b.id).collect();
    for id in ids {
        g.deal(None, Target::Building(id), AttackType::Melee, 100_000_000, &[]);
    }
    g.step();
    assert_eq!(g.winner(), Some(1));
    // The ground under the Hatchery is free again.
    let (sx, sy) = g.start_tile(2).unwrap();
    assert!(!g.world.is_blocked(sx, sy));
}

#[test]
fn workers_at_work_dont_wander_off_to_fight() {
    let mut g = Game::demo();
    let (sx, sy) = g.start_tile(1).unwrap();
    // A Zergling walks into Terran's main, holding.
    let z = one(&mut g, 2, "zergling", (sx + 2, sy + 6));
    g.order_hold(&[z]);
    steps(&mut g, 5 * T);
    assert!(g.tasks.values().all(|t| !matches!(t, crate::game::Task::Idle)) || g.tasks.len() >= 4);
    assert!(hp(&g, z) == 35_000, "SCVs keep gathering unless told to fight");
}

#[test]
fn a_fight_runs_the_same_way_twice() {
    let a = crate::fights::fight(0);
    let b = crate::fights::fight(0);
    assert_eq!(a, b);
    let _ = run;
}

#[test]
fn devourer_spores_stack_and_guardian_acid_slows() {
    // Each Devourer hit takes 10% off every defense, up to 9 stacks, for 30 s.
    let mut g = flat_game(30, 12);
    let d = one(&mut g, 2, "devourer", (4, 5));
    let bc = one(&mut g, 1, "battlecruiser", (8, 5));
    g.order_hold(&[bc]);
    g.fighters.get_mut(&bc).unwrap().cooldowns = vec![9_999_999];
    g.step();
    g.order_attack(&[d], Target::Unit(bc));
    steps(&mut g, 10 * T);
    let stacks = g.fighter(bc).unwrap().weaken.0;
    assert!(stacks >= 2, "{stacks} stacks after 10 s of a 4.2 s cooldown");
    let before = hp(&g, bc);
    g.deal(None, Target::Unit(bc), AttackType::Ranged, 10_000, &[]);
    assert_eq!(before - hp(&g, bc), 10_000 * (1000 - (300 - 100 * stacks as i64).max(0)) / 1000, "30% ranged defense, less 10% a stack");

    // The Guardian's acid slows movement by 25% for 3 s.
    let mut g = flat_game(30, 12);
    let gu = one(&mut g, 2, "guardian", (4, 5));
    let m = one(&mut g, 1, "marine", (11, 5));
    g.order_hold(&[m]);
    g.step();
    g.order_attack(&[gu], Target::Unit(m));
    for _ in 0..2 * T {
        g.step();
        if hp(&g, m) < 40_000 {
            break;
        }
    }
    assert_eq!(g.fighter(m).unwrap().slow.map(|s| s.0), Some(25));
}

#[test]
fn abilities_wait_out_their_cooldowns() {
    // A spell: Ensnare, 5 s.
    let mut g = flat_game(30, 12);
    let q = one(&mut g, 2, "queen", (4, 5));
    let ms = place(&mut g, 1, "marine", 2, (10, 5));
    g.order_hold(&ms);
    g.fighters.get_mut(&q).unwrap().mana = 200_000;
    g.step();
    cast(&mut g, q, "Ensnare", CastTarget::Unit(ms[0])).unwrap();
    assert_eq!(g.cast(q, "Ensnare", CastTarget::Unit(ms[0])), Err(Refusal::CoolingDown));
    steps(&mut g, 5 * T);
    g.cast(q, "Ensnare", CastTarget::Unit(ms[0])).unwrap();

    // Invisibility's cooldown starts when it ends: a burrowed Zergling that attacks
    // is seen, and can't burrow again for 5 s.
    let mut g = flat_game(30, 12);
    let z = one(&mut g, 2, "zergling", (6, 5));
    let m = one(&mut g, 1, "marine", (8, 5));
    research(&mut g, 2, "burrow");
    g.order_hold(&[m]);
    g.fighters.get_mut(&m).unwrap().cooldowns = vec![9_999_999];
    g.cast(z, "Burrow", CastTarget::Myself).unwrap();
    g.order_hold(&[z]);
    steps(&mut g, 10 * T);
    assert!(g.invisible(z), "it lasts while the Zergling holds");
    g.order_attack(&[z], Target::Unit(m));
    for _ in 0..2 * T {
        g.step();
        if !g.invisible(z) {
            break;
        }
    }
    assert!(!g.invisible(z));
    assert_eq!(g.cast(z, "Burrow", CastTarget::Myself), Err(Refusal::CoolingDown));
    steps(&mut g, 5 * T);
    g.cast(z, "Burrow", CastTarget::Myself).unwrap();

    // Stim's starts when it wears off: 10 s of Stim, then 10 s of waiting.
    let mut g = flat_game(30, 12);
    let f = one(&mut g, 1, "firebat", (5, 5));
    cast(&mut g, f, "Stim", CastTarget::Myself).unwrap();
    steps(&mut g, 10 * T + 1);
    assert!(g.fighter(f).unwrap().stim.is_none());
    assert_eq!(g.cast(f, "Stim", CastTarget::Myself), Err(Refusal::CoolingDown));
    steps(&mut g, 10 * T);
    g.cast(f, "Stim", CastTarget::Myself).unwrap();
}


/// Henry, 2026-12-10: "the projectiles should deal damage when they hit", with the
/// timing "bound to the art", melee too. A Hydralisk (the 2x2 beetle) throws its horn at
/// its launch frame and the damage lands when the horn arrives; a Zergling's (the 1x1's)
/// strike lands at its strike frame.
#[test]
fn attacks_land_when_their_art_says() {
    let mut g = flat_game(24, 12);
    let hyd = one(&mut g, 1, "hydralisk", (5, 5));
    let ling = one(&mut g, 2, "zergling", (9, 5));
    g.order_hold(&[ling]);
    g.order_attack(&[hyd], Target::Unit(ling));
    let k = g.world.unit(ling).unwrap().kind;
    let (mut started, mut launched, mut landed) = (None, None, None);
    for _ in 0..2 * T {
        g.step();
        let now = g.world.tick;
        if started.is_none() && !g.fighter(hyd).unwrap().swings.is_empty() {
            started = Some(now);
        }
        if launched.is_none() && !g.shots.is_empty() {
            launched = Some(now);
            assert_eq!(g.shots[0].projectile, "horn");
        }
        if hp(&g, ling) < g.max_hp(k) {
            landed = Some(now);
            break;
        }
    }
    let (started, launched, landed) = (started.unwrap(), launched.unwrap(), landed.unwrap());
    // The horn leaves at frame 1, as it's drawn facing east: 2 ticks in (sped up to
    // fit the Hydralisk's attacks).
    let hk = g.world.unit(hyd).unwrap().kind;
    let swing = g.combat_kinds[hk].attacks[0].swing.clone().unwrap();
    let cooldown = g.combat_kinds[hk].attacks[0].cooldown;
    assert_eq!(launched - started, swing.ticks_to(cooldown) as u64);
    // Then it flies 20 px a tick over about four tiles.
    assert!((4..=8).contains(&(landed - launched)), "{} ticks in the air", landed - launched);

    // A Zergling's strike lands at its frame 4 of 8, sped up to its quick attacks.
    let mut g = flat_game(24, 12);
    let ling = one(&mut g, 2, "zergling", (5, 5));
    let marine = one(&mut g, 1, "marine", (6, 5));
    g.order_hold(&[marine]);
    g.order_attack(&[ling], Target::Unit(marine));
    let mk = g.world.unit(marine).unwrap().kind;
    let (mut started, mut landed) = (None, None);
    for _ in 0..T {
        g.step();
        if started.is_none() && !g.fighter(ling).unwrap().swings.is_empty() {
            started = Some(g.world.tick);
        }
        if hp(&g, marine) < g.max_hp(mk) {
            landed = Some(g.world.tick);
            break;
        }
    }
    let lk = g.world.unit(ling).unwrap().kind;
    let (swing, cooldown) = (g.combat_kinds[lk].attacks[0].swing.clone().unwrap(), g.combat_kinds[lk].attacks[0].cooldown);
    assert_eq!(landed.unwrap() - started.unwrap(), swing.ticks_to(cooldown) as u64);
}

/// Henry, 2026-12-13: "the shot timing shouldn't depend on facing". The 2x2 beetle is drawn
/// letting its horn fly at frame 0 facing north, 1 facing east and 2 facing north-east, and
/// the raptor's katana lands at frame 1 facing north and 4 facing east. In the game a
/// Hydralisk's horn leaves, and a raptor's slash lands, as many ticks after it starts
/// whichever of the eight ways it faces: as many as its east facing is drawn to take.
#[test]
fn an_attack_is_timed_alike_whichever_way_it_faces() {
    let field = vec![".".repeat(24); 24].join("\n");
    let ways = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    // The horn: ticks from the start of the attack to the shot leaving.
    let mut horn = Vec::new();
    for (dx, dy) in ways {
        let mut g = flat_game(24, 24);
        let hyd = one(&mut g, 1, "hydralisk", (12, 12));
        let ling = one(&mut g, 2, "zergling", (12 + 3 * dx, 12 + 3 * dy));
        g.order_hold(&[hyd]);
        g.order_hold(&[ling]);
        g.order_attack(&[hyd], Target::Unit(ling));
        let mut started = None;
        for _ in 0..2 * T {
            g.step();
            started = started.or(g.fighter(hyd).unwrap().swings.first().map(|s| s.started));
            if let Some(shot) = g.shots.first() {
                horn.push(shot.launched - started.expect("it began its attack before the horn left"));
                break;
            }
        }
    }
    let hk = flat_game(2, 2).world.kind_index("hydralisk").unwrap();
    let a = &flat_game(2, 2).combat_kinds[hk].attacks[0];
    assert_eq!(horn, [a.swing.as_ref().unwrap().ticks_to(a.cooldown) as u64; 8], "the horn, facing each way");
    assert!(horn[0] > 0, "it's drawn leaving after the first frame, facing east");
    // The katana, on a Zergling drawn as the raptor: ticks from the start to the hit landing.
    let mut slash = Vec::new();
    for (dx, dy) in ways {
        let mut g = crate::fights::game_drawn_as(&field, &[("zergling", "raptor")]);
        let ling = one(&mut g, 2, "zergling", (12, 12));
        let marine = one(&mut g, 1, "marine", (12 + dx, 12 + dy));
        let mk = g.world.unit(marine).unwrap().kind;
        g.order_hold(&[marine]);
        g.order_attack(&[ling], Target::Unit(marine));
        let mut started = None;
        for _ in 0..2 * T {
            g.step();
            started = started.or(g.fighter(ling).unwrap().swings.first().map(|s| s.started));
            if hp(&g, marine) < g.max_hp(mk) {
                slash.push(g.world.tick - started.expect("it began its attack before the hit landed"));
                break;
            }
        }
    }
    assert_eq!(slash.len(), 8);
    assert!(slash.iter().all(|&t| t == slash[0] && t > 0), "the katana, facing each way: {slash:?}");
}

/// A shot in the air when its target dies is wasted; an attack whose target dies before
/// its launch is called off, and the unit can attack again at once.
#[test]
fn a_shot_at_a_target_thats_gone_is_wasted() {
    let mut g = flat_game(24, 12);
    let hyd = one(&mut g, 1, "hydralisk", (5, 5));
    let ling = one(&mut g, 2, "zergling", (11, 5));
    g.order_hold(&[ling]);
    g.order_attack(&[hyd], Target::Unit(ling));
    for _ in 0..2 * T {
        g.step();
        if !g.shots.is_empty() {
            break;
        }
    }
    assert_eq!(g.shots.len(), 1, "a horn in the air");
    // The Zergling goes before the horn lands.
    g.fighters.get_mut(&ling).unwrap().hp = 0;
    steps(&mut g, T);
    assert!(g.shots.is_empty(), "it landed on nothing");
    // A swing at something that's gone is called off, its cooldown given back.
    let ling2 = one(&mut g, 2, "zergling", (9, 5));
    g.order_hold(&[ling2]);
    g.order_attack(&[hyd], Target::Unit(ling2));
    for _ in 0..2 * T {
        g.step();
        if !g.fighter(hyd).unwrap().swings.is_empty() {
            break;
        }
    }
    assert!(!g.fighter(hyd).unwrap().swings.is_empty(), "a swing under way");
    g.fighters.get_mut(&ling2).unwrap().hp = 0;
    steps(&mut g, 4);
    assert!(g.fighter(hyd).unwrap().swings.is_empty() && g.shots.is_empty(), "called off, nothing thrown");
    assert_eq!(g.fighter(hyd).unwrap().cooldowns[0], 0, "free to attack again");
}

/// The dinosaurs' attacks (`art`): an ostrich's burst throws its pellets from two places by
/// turns, splitting its damage between them; a raptor's eye beam does its damage as it leaves
/// and shows a while after; a pterosaur's bolts leave two at once, at each of two frames.
#[test]
fn bursts_and_pairs_split_their_damage_and_beams_land_as_they_leave() {
    let field = vec![".".repeat(24); 12].join("\n");
    let dinosaurs = crate::fights::DINOSAURS;
    // An ostrich (a Marine) at a Zergling holding still.
    let mut g = crate::fights::game_drawn_as(&field, &dinosaurs);
    let ostrich = one(&mut g, 1, "marine", (5, 5));
    let ling = one(&mut g, 2, "zergling", (9, 5));
    g.order_hold(&[ling]);
    g.order_attack(&[ostrich], Target::Unit(ling));
    let mut shots: std::collections::BTreeMap<u32, (u64, i64)> = std::collections::BTreeMap::new();
    let mut started = None;
    for _ in 0..2 * T {
        g.step();
        let f = g.fighter(ostrich).unwrap();
        started = started.or(f.swings.iter().map(|s| s.started).min());
        for s in g.shots.iter().filter(|s| s.source == Target::Unit(ostrich) && Some(s.launched) < started.map(|t| t + 20)) {
            assert_eq!(s.projectile, "pellet");
            shots.entry(s.shot).or_insert((s.launched, s.damage));
        }
    }
    let mk = g.world.unit(ostrich).unwrap().kind;
    let a = &g.combat_kinds[mk].attacks[0];
    let releases = a.swing.as_ref().unwrap().releases(a.cooldown);
    assert!(releases.len() >= 6, "a burst: {releases:?}");
    assert_eq!(shots.len(), releases.len());
    assert!(shots.keys().copied().eq(0..releases.len() as u32), "each shot of the burst once: {shots:?}");
    assert_eq!(shots.values().map(|s| s.1).sum::<i64>(), a.damage, "the attack's damage, shared");
    let launched: Vec<u64> = shots.values().map(|s| s.0 - started.unwrap()).collect();
    assert_eq!(launched, releases.iter().map(|&t| t as u64).collect::<Vec<_>>());

    // A raptor (a Hydralisk) at a Zergling: the damage lands on the tick the beam leaves.
    let mut g = crate::fights::game_drawn_as(&field, &dinosaurs);
    let raptor = one(&mut g, 1, "hydralisk", (5, 5));
    let ling = one(&mut g, 2, "zergling", (9, 5));
    let lk = g.world.unit(ling).unwrap().kind;
    g.order_hold(&[ling]);
    g.order_attack(&[raptor], Target::Unit(ling));
    let mut fired = None;
    for _ in 0..2 * T {
        g.step();
        assert!(g.shots.is_empty(), "nothing flies");
        if fired.is_none() && !g.beams.is_empty() {
            fired = Some(g.world.tick);
            assert!(hp(&g, ling) < g.max_hp(lk), "its damage is done");
            assert_eq!((g.beams[0].unit, g.beams[0].projectile.as_str()), (raptor, "beam"));
        }
        if fired.is_some_and(|t| g.world.tick == t + 8) {
            assert_eq!(g.beams.len(), 1, "it shows 7 ticks and fades for 2");
        }
        if fired.is_some_and(|t| g.world.tick == t + 9) {
            assert!(g.beams.iter().all(|b| b.launched > fired.unwrap()), "then it's gone");
        }
    }
    assert!(fired.is_some());

    // A pterosaur (a Guardian) at a Zergling: two bolts at once, then two more.
    let mut g = crate::fights::game_drawn_as(&field, &dinosaurs);
    let ptero = one(&mut g, 1, "guardian", (5, 5));
    let ling = one(&mut g, 2, "zergling", (9, 5));
    g.order_hold(&[ling]);
    g.order_attack(&[ptero], Target::Unit(ling));
    let mut seen: Vec<(u64, u32)> = Vec::new();
    for _ in 0..3 * T {
        g.step();
        for s in g.shots.iter().filter(|s| s.source == Target::Unit(ptero)) {
            assert_eq!(s.projectile, "bolt");
            if !seen.contains(&(s.launched, s.shot)) {
                seen.push((s.launched, s.shot));
            }
        }
    }
    assert!(seen.len() >= 4, "{seen:?}");
    assert_eq!(seen[0].0, seen[1].0, "a pair at once");
    assert!(seen[2].0 > seen[1].0 && seen[2].0 == seen[3].0, "then another: {seen:?}");
    assert_eq!(seen[..4].iter().map(|s| s.1).collect::<Vec<_>>(), [0, 1, 2, 3]);
}

/// Henry, 2026-12-20, "Yes, to the strike": a unit stands still from an attack's start to
/// its strike or launch frame, and a move ordered meanwhile waits for it.
#[test]
fn a_unit_stands_still_from_an_attacks_start_to_its_strike() {
    let mut g = flat_game(40, 12);
    let m = one(&mut g, 1, "marine", (5, 5));
    let z = one(&mut g, 2, "zergling", (8, 5));
    g.order_hold(&[z]);
    g.fighters.get_mut(&z).unwrap().cooldowns = vec![9_999_999];
    g.order_attack(&[m], Target::Unit(z));
    while g.fighter(m).unwrap().swings.is_empty() {
        g.step();
    }
    let at = g.fighter(m).unwrap().swings.iter().map(|s| s.at).max().unwrap();
    assert!(at > g.world.tick + 1, "the Marine's sprite takes a while to its launch frame");
    let start = g.world.unit(m).unwrap().pos;
    g.order_move_units(&[m], Pos::tile_center(5, 1));
    while g.world.tick < at {
        g.step();
        if g.world.tick < at {
            assert_eq!(g.world.unit(m).unwrap().pos, start, "tick {}: it walked before its shot left", g.world.tick);
        }
    }
    steps(&mut g, T / 2);
    assert!(g.world.unit(m).unwrap().pos.dist(start) > TILE as i64 / 2, "and then it goes");
}

/// Each ability is cast (2026-12-20): Stim, on the caster, plays its sprite's special
/// animation and takes effect halfway through it, the unit standing still meanwhile.
#[test]
fn a_cast_takes_effect_at_its_animations_frame() {
    let mut g = flat_game(40, 12);
    let f = one(&mut g, 1, "firebat", (5, 5));
    let kind = g.world.unit(f).unwrap().kind;
    let ai = g.combat_kinds[kind].abilities.iter().position(|a| a.name == "Stim").unwrap();
    let (anim, sw) = g.combat_kinds[kind].abilities[ai].cast.clone().unwrap();
    assert_eq!(anim, AttackType::Special);
    let full = hp(&g, f);
    g.order_move_units(&[f], Pos::tile_center(35, 5));
    g.step();
    let start = g.world.unit(f).unwrap().pos;
    g.cast(f, "Stim", CastTarget::Myself).unwrap();
    let c = g.fighter(f).unwrap().casting.clone().unwrap();
    assert_eq!(c.at - c.started, sw.ticks_to(0) as u64);
    assert_eq!(sw.at[crate::art::TIMED], sw.frames / 2, "halfway");
    // (It takes effect in the step that starts at that tick, as a hit lands.)
    while g.world.tick < c.at {
        assert!(g.fighter(f).unwrap().stim.is_none() && hp(&g, f) == full, "not yet");
        g.step();
    }
    assert_eq!(g.world.unit(f).unwrap().pos, start, "it stood still");
    g.step();
    assert!(g.fighter(f).unwrap().stim.is_some(), "it's stimmed at the frame");
    assert_eq!(full - hp(&g, f), 20_000);
    steps(&mut g, T / 2);
    assert!(g.world.unit(f).unwrap().pos.dist(start) > TILE as i64 / 2, "and its move goes on");
}

/// Which animation each kind of ability is cast with (design/cards.md, M7).
#[test]
fn abilities_are_cast_by_rule() {
    let g = flat_game(10, 10);
    let anim = |unit: &str, ability: &str| {
        let k = g.world.kind_index(unit).unwrap();
        let a = g.combat_kinds[k].abilities.iter().find(|a| a.name == ability).unwrap();
        crate::combat::cast_anim(&a.rules)
    };
    assert_eq!(anim("firebat", "Stim"), Some(AttackType::Special));
    assert_eq!(anim("wraith", "Cloak"), Some(AttackType::Special));
    assert_eq!(anim("science_vessel", "Defensive Matrix"), Some(AttackType::Special));
    assert_eq!(anim("science_vessel", "EMP"), Some(AttackType::Ranged));
    assert_eq!(anim("ghost", "Lockdown"), Some(AttackType::Ranged));
    assert_eq!(anim("queen", "Ensnare"), Some(AttackType::Ranged));
    assert_eq!(anim("battlecruiser", "Yamato"), Some(AttackType::Ranged));
    assert_eq!(anim("siege_tank", "Siege Mode"), None, "its own morph");
    assert_eq!(anim("medic", "Heal"), None, "a channel");
}

/// A path whose goal is built on makes for the open tile nearest it, and of several as
/// near, the one nearest the units on it: on a map that's its own image turned half way
/// round, a unit and its twin end up each other's image. (The tie went by the compass
/// until 2026-12-20: a goal on the map's diagonal, its tiles east and south as good as each
/// other, went east for one side and north for its twin.)
#[test]
fn a_path_built_on_makes_for_the_nearest_open_tile_alike_for_twins() {
    let end = |unit: (i32, i32), goal: (i32, i32)| {
        let mut g = flat_game(20, 20);
        let m = one(&mut g, 1, "marine", unit);
        g.order_move_units(&[m], Pos::tile_center(goal.0, goal.1));
        g.step();
        g.world.set_blocked(goal.0, goal.1, 1, 1, true);
        steps(&mut g, 10 * T);
        g.world.unit(m).unwrap().pos
    };
    let (a, b) = (end((10, 15), (4, 4)), end((9, 4), (15, 15)));
    let w = 20 * TILE;
    assert_eq!(Pos::new(w - b.x, w - b.y), a, "the twin's end, turned back, against the unit's");
}

/// Both tower pictures use the unit attack clock. The cooldown limits the
/// windup, but it never compresses the time a shot spends in the air.
#[test]
fn towers_release_then_hit_on_the_arrival_tick() {
    for (tower, victim, name, speed) in [
        ("missile_turret", "overlord", "needle", 32),
        ("sunken_colony", "scv", "spitter", 20),
    ] {
        for x in [9, 13] {
            let mut g = flat_game(24, 16);
            let k = g.building_kind_index(usize::from(tower == "sunken_colony"), tower).unwrap();
            let id = g.add_building(k, 1, 5, 5, true);
            let u = one(&mut g, 2, victim, (x, 6));
            g.order_hold(&[u]);
            let a = &g.building_combat[k].attacks[0];
            let delay = a.swing.as_ref().unwrap().ticks_to(a.cooldown);
            let full = g.max_hp(g.world.unit(u).unwrap().kind);
            steps(&mut g, delay);
            assert!(g.shots.is_empty());
            assert_eq!(hp(&g, u), full);
            g.step();
            assert_eq!(g.shots.len(), 1);
            let s = &g.shots[0];
            assert_eq!(s.source, Target::Building(id));
            assert_eq!(s.projectile, name);
            assert_eq!(s.launched, delay as u64);
            let pixels = (s.from.dist(s.aim) / crate::terrain::SUB as i64) as u64;
            let flight = pixels.div_ceil(speed);
            assert_eq!(s.arrives - s.launched, flight);
            steps(&mut g, flight as u32 - 1);
            assert_eq!(hp(&g, u), full, "{tower} dealt damage in flight");
            g.step();
            assert!(hp(&g, u) < full, "{tower} missed its arrival tick");
            assert!(g.shots.is_empty());
        }
    }
}

#[test]
fn tower_windup_cancels_but_a_released_projectile_can_outlive_the_tower() {
    let mut g = flat_game(24, 16);
    let k = g.building_kind_index(0, "missile_turret").unwrap();
    let id = g.add_building(k, 1, 5, 5, true);
    let u = one(&mut g, 2, "overlord", (12, 6));
    g.step();
    assert!(g.building(id).unwrap().swings[0].is_some());
    g.fighters.get_mut(&u).unwrap().hp = 0;
    g.step();
    assert!(g.building(id).unwrap().swings[0].is_none());
    assert_eq!(g.building(id).unwrap().cooldowns[0], 0);
    assert!(g.shots.is_empty());
    let next = one(&mut g, 2, "overlord", (12, 6));
    for _ in 0..T {
        g.step();
        if !g.shots.is_empty() {
            break;
        }
    }
    let arrives = g.shots[0].arrives;
    let before = hp(&g, next);
    g.buildings[0].hp = 0;
    g.step();
    assert!(g.building(id).is_none());
    assert_eq!(g.shots.len(), 1);
    while g.world.tick <= arrives {
        g.step();
    }
    assert!(hp(&g, next) < before);
    assert!(g.shots.is_empty());
}

/// A field where a Terran unit has one more ability (as data), and mana.
fn with_ability(w: usize, h: usize, unit: &str, ability: &str) -> Game {
    game_changed(w, h, |f| {
        if let Some(u) = f.units.iter_mut().find(|u| u.id == unit) {
            u.mana = Some(Mana { start: 100.0, max: 200.0, regen: 0.0 });
            u.abilities = vec![toml::from_str(ability).unwrap()];
        }
    })
}

const LIFELINK: &str = r#"kind = "enhanced_attack"
name = "Lifelink"
effects = [{ kind = "lifelink", percent = 50 }]"#;

/// N1: it heals the attacker for a share of the health its attack takes, after defenses,
/// up to its most, and off buildings too.
#[test]
fn lifelink_heals_for_the_health_taken() {
    let mut g = with_ability(24, 12, "marine", LIFELINK);
    let m = one(&mut g, 1, "marine", (5, 5));
    // (Unarmed, and it doesn't regenerate.)
    let z = one(&mut g, 2, "science_vessel", (8, 5));
    g.fighters.get_mut(&m).unwrap().hp = 10_000;
    let full = hp(&g, z);
    while hp(&g, z) == full {
        g.step();
    }
    assert_eq!(hp(&g, m), 10_000 + (full - hp(&g, z)) / 2);
    // Never past its most.
    let most = g.max_hp(g.world.unit(m).unwrap().kind);
    g.fighters.get_mut(&m).unwrap().hp = most - 1_000;
    let before = hp(&g, z);
    while hp(&g, z) == before {
        g.step();
    }
    assert_eq!(hp(&g, m), most);
    assert_eq!(g.cast(m, "Lifelink", CastTarget::Myself), Err(Refusal::Passive), "nothing to switch off");
    // The last of a target's health is all it takes.
    g.fighters.get_mut(&m).unwrap().hp = 10_000;
    g.fighters.get_mut(&z).unwrap().hp = 1_000;
    while alive(&g, z) {
        g.step();
    }
    assert_eq!(hp(&g, m), 10_500);
}

/// Two units with lifelink that would each die of the other's last hit both die: neither
/// is saved by healing first.
#[test]
fn lifelink_saves_nobody_from_a_hit_of_the_same_tick() {
    let mut g = with_ability(24, 12, "marine", LIFELINK);
    let (a, b) = (one(&mut g, 1, "marine", (5, 5)), one(&mut g, 2, "marine", (8, 5)));
    for id in [a, b] {
        g.fighters.get_mut(&id).unwrap().hp = 1_000;
    }
    steps(&mut g, 2 * T);
    assert!(!alive(&g, a) && !alive(&g, b));
}

/// N5: each attack costs mana or health while there's any to pay with, for more damage.
#[test]
fn a_paid_attack_costs_and_does_more_while_it_can_pay() {
    // Whole attacks, so that nothing's cut by a defense.
    for (text, name) in [("mana_cost = 40", "mana"), ("health_cost = 15", "health")] {
        let mut g = with_ability(24, 12, "marine", &format!("kind = \"enhanced_attack\"\nname = \"Hard\"\ndamage_percent = 50\n{text}"));
        let m = one(&mut g, 1, "marine", (5, 5));
        let o = one(&mut g, 2, "overlord", (8, 5));
        let kind = g.world.unit(m).unwrap().kind;
        let base = g.attack_damage(1, kind, &g.combat_kinds[kind].attacks[0].clone());
        let mut hits = Vec::new();
        let (mut last, start) = (hp(&g, o), (mana(&g, m), hp(&g, m)));
        while hits.len() < 4 {
            g.step();
            let now = hp(&g, o);
            if now < last - 1_000 {
                hits.push(last - now);
            }
            last = now;
        }
        // 100 mana pays for two at 40; 40 health for two at 15 (never the last of it).
        let near = |x: i64, y: i64| (x - y).abs() < 100;
        assert!(near(hits[0], base * 3 / 2) && near(hits[1], base * 3 / 2), "{name}: {hits:?}");
        assert!(near(hits[2], base) && near(hits[3], base), "{name}: {hits:?}");
        let paid = if name == "mana" { start.0 - mana(&g, m) } else { start.1 - hp(&g, m) };
        assert_eq!(paid, if name == "mana" { 80_000 } else { 30_000 });
        // Switched off, it costs nothing.
        g.fighters.get_mut(&m).unwrap().mana = 100_000;
        g.fighters.get_mut(&m).unwrap().hp = 40_000;
        g.cast(m, "Hard", CastTarget::Myself).unwrap();
        let (mana0, hp0) = (mana(&g, m), hp(&g, m));
        steps(&mut g, 3 * T);
        assert_eq!((mana(&g, m), hp(&g, m)), (mana0, hp0), "{name}");
        g.cast(m, "Hard", CastTarget::Myself).unwrap();
        steps(&mut g, 3 * T);
        assert!(mana(&g, m) < mana0 || hp(&g, m) < hp0, "{name}: and on again");
    }
}

/// An attack called off before it strikes gives back what it was paid.
#[test]
fn a_paid_attack_called_off_gives_it_back() {
    let mut g = with_ability(24, 12, "marine", "kind = \"enhanced_attack\"\nname = \"Hard\"\ndamage_percent = 50\nmana_cost = 40");
    let m = one(&mut g, 1, "marine", (5, 5));
    let z = one(&mut g, 2, "zergling", (8, 5));
    g.order_hold(&[z]);
    while g.fighter(m).unwrap().swings.is_empty() {
        g.step();
    }
    assert_eq!(mana(&g, m), 60_000);
    g.world.despawn(z);
    steps(&mut g, T);
    assert_eq!(mana(&g, m), 100_000);
}

const BLINK: &str = "kind = \"blink\"\nname = \"Blink\"\nmana_cost = 50\nrange = 4\ncooldown = 2";

/// N3: to where it's aimed, or as far toward it as it goes, and only where it could walk.
#[test]
fn blink_goes_to_a_spot_it_could_walk_to() {
    let mut g = with_ability(30, 12, "marine", BLINK);
    let m = one(&mut g, 1, "marine", (5, 5));
    let at = |g: &Game| g.world.unit(m).unwrap().pos;
    cast(&mut g, m, "Blink", CastTarget::Point(Pos::tile_center(8, 5))).unwrap();
    assert!(at(&g).dist(Pos::tile_center(8, 5)) < 8, "there: {:?}", at(&g));
    assert_eq!(mana(&g, m), 50_000);
    assert_eq!(g.cast(m, "Blink", CastTarget::Point(Pos::tile_center(5, 5))), Err(Refusal::CoolingDown));
    steps(&mut g, 2 * T);
    // Too far: four tiles of the way.
    let from = at(&g);
    cast(&mut g, m, "Blink", CastTarget::Point(Pos::tile_center(25, 5))).unwrap();
    assert!((from.dist(at(&g)) - 4 * TILE as i64).abs() < 8);
    // Nowhere to go: the spot it's on.
    g.fighters.get_mut(&m).unwrap().mana = 200_000;
    steps(&mut g, 2 * T);
    assert_eq!(g.cast(m, "Blink", CastTarget::Point(at(&g))), Err(Refusal::BadTarget));
}

/// It doesn't cross to ground it couldn't walk to, and lands short of a wall.
#[test]
fn blink_never_leaves_its_ground() {
    let mut g = with_ability(14, 9, "marine", BLINK);
    // A wall down the middle.
    g.world.set_blocked(6, 0, 2, 9, true);
    let m = one(&mut g, 1, "marine", (4, 4));
    let there = g.world.landing(m, Pos::tile_center(8, 4), 4 * TILE as i64);
    assert!(there.is_none_or(|p| p.tile().0 < 6), "{there:?}");
    // Along the wall is fine.
    assert!(g.world.landing(m, Pos::tile_center(4, 1), 4 * TILE as i64).is_some());
}

/// N4: it takes mana, up to its amount, and as much health.
#[test]
fn mana_burn_takes_mana_and_deals_it() {
    let burn = "kind = \"mana_burn\"\nname = \"Burn\"\nmana_cost = 50\nrange = 5\namount = 40\ncooldown = 0.5";
    let mut g = with_ability(30, 12, "marine", burn);
    let m = one(&mut g, 1, "marine", (5, 5));
    let q = one(&mut g, 2, "queen", (8, 5));
    g.order_hold(&[m, q]);
    steps(&mut g, 4);
    g.fighters.get_mut(&q).unwrap().mana = 60_000;
    let special = g.unit_defenses(q, 2, g.world.unit(q).unwrap().kind)[2];
    let k = g.world.unit(q).unwrap().kind;
    let slack = 60 * (g.combat_kinds[k].regen + g.combat_kinds[k].mana.unwrap().2) + 100;
    g.fighters.get_mut(&m).unwrap().cooldowns = vec![10_000];
    g.combat_events.watch();
    for (left, burnt) in [(20_000, 40_000), (0, 20_000)] {
        let before = hp(&g, q);
        cast(&mut g, m, "Burn", CastTarget::Unit(q)).unwrap();
        g.step();
        assert!((mana(&g, q) - left).abs() <= slack, "{}", mana(&g, q));
        // What was burnt is seen, for the mana bar.
        let seen = g.combat_events.recent().filter_map(|(_, e)| match e {
            crate::combat_events::CombatEvent::Drained { unit, was, now } if *unit == q => Some(was - now),
            _ => None,
        }).last().unwrap();
        assert!((seen - burnt).abs() <= slack, "{seen}");
        assert!((before - hp(&g, q) - burnt * (1000 - special) / 1000).abs() <= 2 * slack, "{}", before - hp(&g, q));
        steps(&mut g, T / 2);
        g.fighters.get_mut(&q).unwrap().mana = left;
    }
    // One with no mana can't be burnt.
    let z = one(&mut g, 2, "zergling", (7, 7));
    assert_eq!(g.cast(m, "Burn", CastTarget::Unit(z)), Err(Refusal::NotEnoughMana));
    g.fighters.get_mut(&m).unwrap().mana = 100_000;
    assert_eq!(g.cast(m, "Burn", CastTarget::Unit(z)), Err(Refusal::BadTarget));
}

/// N2: every raise, on whoever it's meant for, for as long as it lasts, and the same one
/// twice worth once.
#[test]
fn a_buff_raises_what_it_says_on_whom_it_says() {
    let raises = "raises = { damage_percent = 50, attack_speed_percent = 40, move_speed_percent = 30, attack_range = 2, melee_defense = 5, ranged_defense = 10, special_defense = 90, health_regen = 24 }";
    let buff = |rest: &str| format!("kind = \"buff\"\nname = \"Up\"\nmana_cost = 10\nduration = 3\ncooldown = 0.5\n{raises}\n{rest}");
    for (rest, target, gets) in [
        ("on = \"self\"", 0, [true, false, false]),
        ("on = \"ally\"\nrange = 6", 1, [false, true, false]),
        ("on = \"area\"\nradius = 2", 0, [true, true, false]),
        ("on = \"area\"\nradius = 1\nrange = 6", 2, [false, false, true]),
    ] {
        let mut g = with_ability(40, 12, "marine", &buff(rest));
        let ids = [one(&mut g, 1, "marine", (5, 5)), one(&mut g, 1, "marine", (6, 5)), one(&mut g, 1, "marine", (11, 5))];
        let foe = one(&mut g, 2, "marine", (6, 6));
        g.world.despawn(foe);
        g.order_hold(&ids);
        let kind = g.world.unit(ids[0]).unwrap().kind;
        let a = g.combat_kinds[kind].attacks[0].clone();
        let numbers = |g: &Game, id: u32| (g.unit_attack_damage(id, 1, kind, &a), g.attack_speed(id, 1, kind), g.speed_percent(id, 1, kind), g.unit_attack_range(id, 1, kind, &a), g.unit_defenses(id, 1, kind));
        let plain = numbers(&g, ids[0]);
        for &id in &ids {
            g.fighters.get_mut(&id).unwrap().hp = 10_000;
        }
        let aim = match (rest.contains("range"), target) {
            (false, _) => CastTarget::Myself,
            (true, 1) => CastTarget::Unit(ids[1]),
            (true, _) => CastTarget::Point(Pos::tile_center(11, 5)),
        };
        cast(&mut g, ids[0], "Up", aim).unwrap();
        g.step();
        // Twice is worth once.
        steps(&mut g, T);
        cast(&mut g, ids[0], "Up", aim).unwrap();
        g.step();
        let most = (crate::data::MOST_DEFENSE * 10.0) as i64;
        for (i, &id) in ids.iter().enumerate() {
            let now = numbers(&g, id);
            if gets[i] {
                assert_eq!(now.0, plain.0 * 3 / 2, "{rest}");
                assert_eq!(now.1, plain.1 + 40, "{rest}");
                assert_eq!(now.2, plain.2 * 130 / 100, "{rest}");
                assert_eq!(now.3, plain.3 + 2 * (32 * crate::terrain::SUB) as i64, "{rest}");
                assert_eq!(now.4, [plain.4[0] + 50, plain.4[1] + 100, (plain.4[2] + 900).min(most)], "{rest}");
                assert!(hp(&g, id) > 20_000, "{rest}: it regenerates");
            } else {
                assert_eq!(now, plain, "{rest}");
                assert_eq!(hp(&g, id), 10_000, "{rest}");
            }
        }
        steps(&mut g, 3 * T + 2);
        for &id in &ids {
            assert_eq!(numbers(&g, id), plain, "{rest}: over");
        }
    }
}

/// An aura is always on its side's units around, itself too, and goes when they're apart.
#[test]
fn an_aura_is_on_whoever_is_near() {
    let mut g = with_ability(40, 12, "marine", "kind = \"buff\"\nname = \"Up\"\non = \"aura\"\nradius = 3\nraises = { melee_defense = 10 }");
    let (m, near) = (one(&mut g, 1, "marine", (5, 5)), one(&mut g, 1, "medic", (7, 5)));
    let (far, foe) = (one(&mut g, 1, "medic", (15, 5)), one(&mut g, 2, "overlord", (5, 7)));
    g.order_hold(&[m]);
    steps(&mut g, 7);
    let raised = |g: &Game, id: u32| g.fighter(id).unwrap().raised.defenses[0];
    assert_eq!([m, near, far, foe].map(|id| raised(&g, id)), [100, 100, 0, 0]);
    assert_eq!(g.cast(m, "Up", CastTarget::Myself), Err(Refusal::Passive));
    let to = Pos::tile_center(15, 7);
    g.world.place(near, to);
    steps(&mut g, 7);
    assert_eq!(raised(&g, near), 0);
}

/// A big unit that fights hand to hand gets right up to a building and strikes it as often
/// as it can, by itself and with others, who spread round it. (It stopped a tile short, and
/// struck it a fifth of the time or never: 2026-12-23.)
#[test]
fn big_units_strike_the_building_they_are_sent_at() {
    for many in [1, 4] {
        for from in [(4, 5), (4, 15), (20, 15)] {
            let mut g = flat_game(26, 22);
            g.step();
            let k = g.building_kind_index(1, "hatchery").unwrap();
            let b = g.add_building(k, 2, 11, 9, true);
            let ids = place(&mut g, 1, "ultralisk", many, from);
            assert!(g.world.kinds[g.world.unit(ids[0]).unwrap().kind].wide());
            let whole = g.building(b).unwrap().hp;
            g.order_attack_move(&ids, Pos::tile_center(12, 10));
            for _ in 0..8 * T {
                g.buildings.iter_mut().find(|x| x.id == b).unwrap().hp = whole;
                g.step();
            }
            let kind = g.world.unit(ids[0]).unwrap().kind;
            let most = many as u32 * 10 * T / g.combat_kinds[kind].attacks[0].cooldown;
            // (Each blow starts its cooldown over.)
            let wait = |g: &Game, id: u32| g.fighter(id).unwrap().cooldowns[0];
            let mut blows = 0;
            for _ in 0..10 * T {
                let was: Vec<u32> = ids.iter().map(|&id| wait(&g, id)).collect();
                // (Kept standing, however hard they strike it.)
                g.buildings.iter_mut().find(|x| x.id == b).unwrap().hp = whole;
                g.step();
                blows += ids.iter().zip(was).filter(|(id, w)| wait(&g, **id) > *w).count() as u32;
            }
            assert!(blows * 10 >= most * 8, "{many} from {from:?}: {blows} blows of the {most} they could strike");
        }
    }
}

/// A unit in the middle of a jump over a cliff does nothing else until it's landed: it doesn't
/// strike, and can't cast or be made to. It can be hit all the while.
#[test]
fn a_unit_jumping_a_cliff_does_nothing_else_till_it_lands_and_can_be_hit() {
    use crate::data::{Faction, Movement, RULES_TOML, Rules};
    use crate::test_factions::TERRAN_TOML;
    use crate::game::MapResources;
    use crate::map::Map;
    let mut f = Faction::parse(TERRAN_TOML).unwrap();
    let climber = f.units.iter_mut().find(|u| u.id == "firebat").unwrap();
    (climber.sprite, climber.movement) = ("raptor".into(), vec![Movement::Walk, Movement::Climb]);
    // A strip of high ground across the middle, its face to the south.
    let map: Vec<String> = (0..14).map(|y| match y { 0..6 => "'", 6 => "#", _ => "." }.repeat(20)).collect();
    let mut g = Game::new(Map::parse(&map.join("\n")).unwrap(), MapResources { matter_per_patch: 0, energy_per_node: 0 }, Rules::parse(RULES_TOML).unwrap(), vec![f.clone(), f], &[0, 1]);
    let kinds = [(1, "firebat"), (2, "marine")].map(|(p, id)| g.unit_kind_index(g.player(p).faction, id).unwrap());
    let a = g.spawn_unit(1, kinds[0], Pos::tile_center(10, 9));
    let b = g.spawn_unit(2, kinds[1], Pos::tile_center(12, 3));
    g.order_hold(&[b]);
    g.order_move_units(&[a], Pos::tile_center(10, 3));
    let (mut jumping, mut hit) = (0, false);
    for _ in 0..10 * T {
        let was = (g.world.unit(a).unwrap().jump.is_some(), hp(&g, a), hp(&g, b));
        if was.0 {
            jumping += 1;
            assert_eq!(g.cast(a, "Stim", CastTarget::Myself), Err(Refusal::Busy));
            // (Told to fight in the middle of it, it still lands first.)
            g.order_attack(&[a], Target::Unit(b));
        }
        g.step();
        if was.0 && g.world.unit(a).is_some_and(|u| u.jump.is_some()) {
            assert_eq!(hp(&g, b), was.2, "it strikes nobody");
            hit |= hp(&g, a) < was.1;
        }
        if hp(&g, b) < 40_000 {
            break;
        }
    }
    assert!(jumping > 10 && hit, "{jumping} ticks in a jump, hit in it: {hit}");
    assert!(hp(&g, b) < 40_000, "and then it fights");
}
