//! What a person's handed-over buildings make, whatever is and isn't handed over.

use autorts_sim::cards::{self, Deck};
use autorts_sim::data::Resource;
use autorts_sim::game::{Game, Job, Task};
use autorts_sim::terrain::{Pos, TILE};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::Bot;
use crate::matches::{Setup, Team, step};
use autorts_sim::test_factions::TestFaction;

/// A match just begun between two people who do nothing, the first with a deck on one of the
/// setups and with these of its buildings up beside its main one: the game, the sides, and the
/// ids of the buildings, the main one first.
fn begun(setup: &str, seed: u64, up: &[&str]) -> (Game, [Bot; 2], Vec<u32>) {
    let at = cards::setups().iter().position(|s| s.id == setup).unwrap();
    let mut m = Setup::test([TestFaction::Terran, TestFaction::Terran], ["tactics5", "tactics5"], seed, 30);
    m.teams[0] = Team::Own(cards::faction(&Deck::drafted_on(at, seed)).unwrap().to_toml());
    let (mut g, bots) = m.start().unwrap();
    let faction = g.player(1).faction;
    let home = g.start_tile(1).unwrap();
    let mut ids = vec![g.buildings.iter().find(|b| b.owner == 1).unwrap().id];
    for id in up {
        let k = g.building_kind_index(faction, id).unwrap();
        let (x, y) = (5..24).flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (home.0 + dx, home.1 + dy)))).find(|&(x, y)| g.can_place(1, k, x, y)).unwrap();
        ids.push(g.add_building(k, 1, x, y, true));
    }
    g.players[0].supply_cap2 = 200;
    (g, bots, ids)
}

fn rich(g: &mut Game, matter: u64, energy: u64) {
    g.players[0].matter_milli = matter * 1000;
    g.players[0].energy_milli = energy * 1000;
}

/// Plays on, and checks every tick that only these buildings make anything, and that nothing's
/// been put up.
fn play(g: &mut Game, bots: &mut [Bot; 2], seconds: u32, handed: &[u32]) {
    let standing = g.buildings.iter().filter(|b| b.owner == 1).count();
    for _ in 0..seconds * TICKS_PER_SECOND {
        step(g, bots);
        // (What the depots would give: these sides have none.)
        g.players[0].supply_cap2 = 200;
        for b in g.buildings.iter().filter(|b| b.owner == 1 && !handed.contains(&b.id)) {
            assert!(b.active.is_empty() && b.queue.is_empty(), "a {} nobody handed over makes something", g.building_kinds[b.kind].id);
        }
        assert!(!g.tasks.iter().any(|(id, t)| matches!(t, Task::Build { .. }) && g.world.unit(*id).is_some_and(|u| u.owner == 1)), "a building's being put up");
    }
    assert_eq!(g.buildings.iter().filter(|b| b.owner == 1).count(), standing);
}

fn fighters(g: &Game) -> Vec<(usize, usize)> {
    (0..g.units.len()).filter(|&k| g.units[k].gather.is_empty()).map(|k| (k, g.count_units(1, k))).filter(|n| n.1 > 0).collect()
}

/// One building of several handed over makes its own units and nothing else does, on every
/// setup and with nothing seen of the enemy; and it doesn't stand idle for want of a choice.
#[test]
fn one_building_handed_over_is_kept_busy_and_the_rest_are_left_alone() {
    for (setup, up, which) in [("one_path", &["den", "lair", "sanctum"][..], 1), ("one_path", &["den", "lair", "sanctum"], 2), ("one_path", &["den", "lair", "sanctum"], 3), ("two_paths", &["west_den", "east_den", "east_lair"], 3), ("changers", &["den", "lair"], 1), ("workshops", &["den", "workshop"], 1), ("one_hall", &["den"], 0)] {
        for seed in 1..=2 {
            let (mut g, mut bots, ids) = begun(setup, seed, up);
            rich(&mut g, 5000, 3000);
            bots[0].automate(&g, &[ids[which]], true);
            let handed = [ids[which]];
            // (A main building makes its first workers before any.)
            play(&mut g, &mut bots, if which == 0 { 200 } else { 100 }, &handed);
            let made: usize = fighters(&g).iter().map(|n| n.1).sum();
            assert!(made >= 3, "{setup} {seed}, building {which}: {made} fighters made: {}", bots[0].plan_says(&g));
            assert!(g.building(ids[which]).unwrap().active.len() == 1, "{setup} {seed}, building {which} stands idle: {}", bots[0].plan_says(&g));
        }
    }
}

/// A second building handed over when nothing's been seen of the enemy yet, and the first army
/// was chosen without it, doesn't wait till something has. (In one deck of six a Lair stood
/// idle beside 5,000 matter, 2026-12-22.) Taken back, it stops, and the other goes on.
#[test]
fn a_building_handed_over_later_is_kept_busy_and_stops_when_its_taken_back() {
    for (setup, seed) in [("one_path", 2), ("workshops", 2), ("changers", 1)] {
        let (mut g, mut bots, ids) = begun(setup, seed, &["den", "lair"]);
        rich(&mut g, 9000, 5000);
        bots[0].automate(&g, &ids[1..2], true);
        play(&mut g, &mut bots, 20, &ids[1..2]);
        bots[0].automate(&g, &ids[2..], true);
        play(&mut g, &mut bots, 5, &ids[1..]);
        assert!(bots[0].intel.roster().next().is_none(), "nothing's been seen");
        for _ in 0..4 {
            play(&mut g, &mut bots, 15, &ids[1..]);
            assert!(!g.building(ids[2]).unwrap().active.is_empty(), "{setup} {seed}, the second stands idle: {}", bots[0].plan_says(&g));
        }
        bots[0].automate(&g, &ids[2..], false);
        // (What it's begun, it finishes.)
        while !g.building(ids[2]).unwrap().active.is_empty() {
            step(&mut g, &mut bots);
        }
        play(&mut g, &mut bots, 30, &ids[1..2]);
        assert!(!g.building(ids[1]).unwrap().active.is_empty(), "{setup} {seed}, the first stopped too");
    }
}

/// A place that makes nothing but healers, handed over alone, makes them for the army there
/// is, and none without one.
#[test]
fn a_chapel_by_itself_makes_healers_for_the_army_there_is() {
    let mut m = Setup::test([TestFaction::Terran, TestFaction::Terran], ["tactics5", "tactics5"], 1, 30);
    m.teams[0] = Team::Own(std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/teams/legion.toml")).unwrap());
    let (mut g, mut bots) = m.start().unwrap();
    let faction = g.player(1).faction;
    let home = g.start_tile(1).unwrap();
    let k = g.building_kind_index(faction, "chapel").unwrap();
    let needs: Vec<usize> = g.building_kinds[k].requires.iter().copied().chain([k]).collect();
    let mut ids = Vec::new();
    for b in needs {
        let (x, y) = (5..24).flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (home.0 + dx, home.1 + dy)))).find(|&(x, y)| g.can_place(1, b, x, y)).unwrap();
        ids.push(g.add_building(b, 1, x, y, true));
    }
    let chapel = [*ids.last().unwrap()];
    rich(&mut g, 3000, 3000);
    bots[0].automate(&g, &chapel, true);
    play(&mut g, &mut bots, 40, &chapel);
    let (healer, soldier) = (g.unit_kind_index(faction, "cleric").unwrap(), g.unit_kind_index(faction, "swordsman").unwrap());
    assert_eq!(g.count_units(1, healer), 0, "a healer for nobody");
    let c = g.building_center(g.building(chapel[0]).unwrap());
    for i in 0..30 {
        g.spawn_unit(1, soldier, Pos::new(c.x + (i % 6) * TILE, c.y + (3 + i / 6) * TILE));
    }
    play(&mut g, &mut bots, 90, &chapel);
    // (How many is for the trials to say. In practice fights at every share the best for thirty
    // was twelve, and with eighteen, as many as it could make by then, they did no better than
    // with none.)
    assert!((1..=12).contains(&g.count_units(1, healer)), "{} healers for thirty", g.count_units(1, healer));
}

/// The main building alone, with nothing but workers to make: it makes them, up to what the
/// bases can use, and no more.
#[test]
fn a_main_building_by_itself_makes_the_workers_the_base_can_use() {
    let (mut g, mut bots, ids) = begun("one_path", 3, &[]);
    let wk = g.world.units.iter().find(|u| u.owner == 1).unwrap().kind;
    bots[0].automate(&g, &ids, true);
    play(&mut g, &mut bots, 120, &ids);
    let early = g.count_units(1, wk);
    assert!(early >= 11, "{early} workers after two minutes");
    play(&mut g, &mut bots, 480, &ids);
    let later = g.count_units(1, wk);
    assert!((16..40).contains(&later), "{later} workers of one base after ten minutes");
    assert!(fighters(&g).is_empty());
}

/// With energy piling up beyond what the army's units would take, the next workers are for
/// matter, and with matter piling up and no energy they're for energy.
#[test]
fn new_workers_go_to_whichever_is_short() {
    for (matter, energy, wants) in [(100, 2000, Resource::Matter), (3000, 0, Resource::Energy)] {
        let (mut g, mut bots, ids) = begun("one_path", 4, &["den", "lair", "sanctum"]);
        bots[0].automate(&g, &ids[..1], true);
        let mut told = Vec::new();
        for _ in 0..40 * TICKS_PER_SECOND {
            rich(&mut g, matter, energy);
            step(&mut g, &mut bots);
            for b in g.buildings.iter().filter(|b| b.owner == 1) {
                // (Just begun.)
                told.extend(b.active.iter().filter_map(|a| if let Job::Train { kind, gather } = &a.job { (a.ticks_left + 1 == g.units[*kind].build_ticks).then_some(*gather)? } else { None }));
            }
        }
        assert!(told.len() >= 2 && told.iter().all(|&r| r == wants), "with {matter} matter and {energy} energy: {told:?}");
    }
}

/// What a person's made by hand counts as part of the army it adds to: with a crowd of one
/// kind there already, that building makes the others.
#[test]
fn units_made_by_hand_count_toward_the_army() {
    let (mut g, mut bots, ids) = begun("one_path", 5, &["den"]);
    rich(&mut g, 5000, 3000);
    bots[0].automate(&g, &ids[1..], true);
    play(&mut g, &mut bots, 2, &ids[1..]);
    let plan = bots[0].army_plan();
    assert!(plan.len() >= 2, "{plan:?}");
    let first = plan.iter().max_by_key(|p| p.1).unwrap().0;
    let before = g.count_units(1, first);
    let c = g.building_center(g.building(ids[1]).unwrap());
    for i in 0..12 {
        g.spawn_unit(1, first, Pos::new(c.x + (i % 4) * TILE, c.y + (3 + i / 4) * TILE));
    }
    play(&mut g, &mut bots, 80, &ids[1..]);
    let others: usize = fighters(&g).iter().filter(|n| n.0 != first).map(|n| n.1).sum();
    assert!(g.count_units(1, first) <= before + 12 + 1 && others >= 3, "{} of the first and {others} others", g.count_units(1, first));
}

/// A place that only researches, handed over alone, researches for the units the person has;
/// and with nothing it would improve, it lets the money be.
#[test]
fn a_workshop_by_itself_researches_for_the_units_there_are() {
    let mut done = 0;
    for seed in 1..=3 {
        let (mut g, mut bots, ids) = begun("workshops", seed, &["den", "lair", "sanctum", "workshop"]);
        rich(&mut g, 3000, 3000);
        bots[0].automate(&g, &ids[4..], true);
        play(&mut g, &mut bots, 5, &ids[4..]);
        assert!(g.building(ids[4]).unwrap().active.is_empty(), "a research for nobody");
        let faction = g.player(1).faction;
        let c = g.building_center(g.building(ids[1]).unwrap());
        let kinds: Vec<usize> = (0..g.units.len()).filter(|&k| g.units[k].faction == faction && g.units[k].gather.is_empty()).collect();
        for (i, k) in kinds.into_iter().enumerate() {
            for n in 0..2 {
                g.spawn_unit(1, k, Pos::new(c.x + (i as i32 % 5) * TILE, c.y + (3 + n) * TILE));
            }
        }
        play(&mut g, &mut bots, 240, &ids[4..]);
        done += g.player(1).research.values().filter(|&&l| l > 0).count();
    }
    assert!(done >= 6, "{done} researched");
}

/// Once the enemy's shown that it can hide, one unit that detects is made where one can be,
/// and only while there's none.
#[test]
fn one_unit_that_detects_is_made_once_the_enemy_hides() {
    // (A deck with one, made at the Lair or before.)
    let detects = |g: &Game| -> Vec<usize> {
        let f = g.player(1).faction;
        let lair = g.building_kind_index(f, "lair").unwrap();
        g.building_kinds[lair].trains.iter().copied().filter(|&k| g.units[k].gather.is_empty() && g.combat_kinds[k].detects()).collect()
    };
    let seed = (1..200).find(|&s| detects(&begun("one_path", s, &[]).0).len() == 1).unwrap();
    let (mut g, mut bots, ids) = begun("one_path", seed, &["den", "lair"]);
    let d = detects(&g)[0];
    rich(&mut g, 3000, 3000);
    bots[0].automate(&g, &ids[2..], true);
    bots[0].intel.seen_invisible = true;
    play(&mut g, &mut bots, 3, &ids[2..]);
    assert_eq!(g.count_units(1, d), 1);
    let first = |g: &Game| g.building(ids[2]).unwrap().active.iter().any(|a| matches!(a.job, Job::Train { kind, .. } if kind == d));
    assert!(first(&g), "it's made before the rest");
}

/// A person's side with everything handed over, against itself with the same deck, is its own
/// image: from the other start it does the same, tick for tick, for its first three minutes.
/// (What's made, where it comes out and what the workers are told, as well as where the
/// stand-in puts its buildings.)
#[test]
fn a_persons_side_plays_the_same_from_both_ends() {
    use crate::matches::MapChoice;
    use crate::mirror::beside_its_image;
    std::thread::scope(|scope| {
        for at in 0..cards::setups().len() {
            scope.spawn(move || {
                let map = ["two-fronts", "causeways"][at % 2];
                let deck = cards::faction(&Deck::drafted_on(at, 7)).unwrap().to_toml();
                let mut m = Setup::own([deck.clone(), deck], ["person5", "person5"], 1, 30);
                m.map = MapChoice::Named(map.to_string());
                let found = beside_its_image(&m, 180).unwrap();
                assert!(found.is_none(), "{} on {map}: {}", cards::setups()[at].id, found.unwrap());
            });
        }
    });
}

/// The buildings handed over know which units are out scouting (and leave them to it).
#[test]
fn whats_handed_over_knows_who_scouts() {
    let (mut g, mut bots) = Setup::test([TestFaction::Terran, TestFaction::Zerg], ["tactics5", "idle"], 1, 5).start().unwrap();
    let hall = g.buildings.iter().find(|b| b.owner == 1).unwrap().id;
    let worker = g.world.units.iter().find(|u| u.owner == 1).unwrap().id;
    bots[0].automate(&g, &[hall], true);
    let [me, _] = &mut bots;
    assert_eq!(me.tactics.as_mut().unwrap().make_scout(&mut g, &me.intel, worker), Ok(()));
    crate::matches::step(&mut g, &mut bots);
    let known = &bots[0].automation.as_ref().unwrap().builder.on_jobs;
    assert_eq!(known.iter().copied().collect::<Vec<_>>(), [worker]);
}

/// A person's buildings leave a research that's worth having the energy it takes: with four
/// Hatcheries making Hydralisks, which take it as fast as three workers bring it in, there was
/// never enough at once for one, however long it went on (2026-12-24).
#[test]
fn a_research_gets_its_energy_beside_units_that_want_it_too() {
    let (mut g, mut bots) = Setup::test([TestFaction::Zerg, TestFaction::Terran], ["tactics5", "idle"], 1, 10).start().unwrap();
    let home = g.start_tile(1).unwrap();
    let mut handed = vec![g.buildings.iter().find(|b| b.owner == 1).unwrap().id];
    for id in ["hatchery", "hatchery", "hatchery", "spawning_pool", "hydralisk_den", "evolution_chamber", "extractor"] {
        let k = g.building_kind_index(g.player(1).faction, id).unwrap();
        let (x, y) = (2..40).flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (home.0 + dx, home.1 + dy)))).find(|&(x, y)| g.can_place(1, k, x, y)).unwrap();
        handed.push(g.add_building(k, 1, x, y, true));
    }
    g.see_now();
    let workers: Vec<u32> = g.jobs.keys().copied().filter(|&id| g.world.unit(id).is_some_and(|u| u.owner == 1)).take(3).collect();
    for id in workers {
        g.set_job(id, Resource::Energy);
    }
    let hydralisk = g.unit_kind_index(g.player(1).faction, "hydralisk").unwrap();
    for i in 0..12 {
        g.spawn_unit(1, hydralisk, Pos::tile_center(home.0 + i % 5, home.1 + 6 + i / 5));
    }
    rich(&mut g, 3000, 0);
    bots[0].automate(&g, &handed, true);
    for _ in 0..240 * TICKS_PER_SECOND {
        step(&mut g, &mut bots);
        // (There has to be room for every unit the energy would make.)
        g.players[0].supply_cap2 = 400;
    }
    let under_way = g.buildings.iter().filter(|b| b.owner == 1 && b.active.iter().any(|a| matches!(a.job, Job::Research { .. }))).count();
    let (done, made) = (g.player(1).research.values().sum::<u32>() as usize + under_way, g.count_units(1, hydralisk));
    assert!(done >= 3 && made > 20, "{done} researched or under way, {made} Hydralisks");
}

/// A person's buildings go on making units while one that researches, handed over with them,
/// has nothing to pay for its research with: energy, and there's no way of getting any.
#[test]
fn a_research_nobody_can_pay_for_stops_nothing() {
    let (mut g, mut bots) = Setup::test([TestFaction::Terran, TestFaction::Zerg], ["tactics5", "idle"], 1, 5).start().unwrap();
    let home = g.start_tile(1).unwrap();
    let mut handed = Vec::new();
    for id in ["barracks", "barracks", "barracks", "engineering_bay"] {
        let k = g.building_kind_index(g.player(1).faction, id).unwrap();
        let (x, y) = (5..24).flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (home.0 + dx, home.1 + dy)))).find(|&(x, y)| g.can_place(1, k, x, y)).unwrap();
        handed.push(g.add_building(k, 1, x, y, true));
    }
    let marine = g.unit_kind_index(g.player(1).faction, "marine").unwrap();
    for i in 0..20 {
        g.spawn_unit(1, marine, Pos::tile_center(home.0 + i % 5, home.1 + 6 + i / 5));
    }
    g.see_now();
    rich(&mut g, 2000, 0);
    bots[0].automate(&g, &handed, true);
    play(&mut g, &mut bots, 60, &handed);
    let made = fighters(&g).iter().map(|f| f.1).sum::<usize>();
    assert!(made >= 26, "{made} fighters, and there were 20 to begin with");
}
