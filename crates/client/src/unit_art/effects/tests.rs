use super::*;
use autorts_sim::fights::{flat_game, place};

fn draw(g: &Game, art: &MatchArt, player: Option<u8>, selection: &[u32]) -> Framebuffer {
    let mut fb = Framebuffer::new();
    fb.px.fill(palette::LOW);
    art.draw(&mut fb, g, Camera { x: 0, y: 0 }, player, selection);
    fb
}

#[test]
fn stacked_marks_have_separate_slots_and_clear_on_expiry() {
    let mut g = flat_game(30, 15);
    let id = place(&mut g, 1, "marine", 1, (7, 6))[0];
    let mut art = MatchArt::new(&g);
    let plain = draw(&g, &art, None, &[]);
    let f = g.fighters.get_mut(&id).unwrap();
    f.poisons.push((0, 1, false));
    f.slow = Some((30, 0, 1));
    f.weaken = (3, 10, 5, 1);
    f.stim = Some((30, 0, 1));
    f.matrix = Some((50_000, 1));
    f.locked = 1;
    let marked = draw(&g, &art, None, &[]);
    let u = g.world.unit(id).unwrap();
    let s = &art.set.units[art.kinds[u.kind].sprite];
    let (x, y) = point(u.pos);
    let top = y - s.stand[art.looks[&id].facing].ay.round() as i32;
    for i in 0..6 {
        let cx = x - 20 + 8 * i;
        assert!((cx - 3..=cx + 3).any(|x| {
            (top - 14..top - 8).any(|y| marked.get(x as usize, y as usize) != plain.get(x as usize, y as usize))
        }));
    }
    g.step();
    art.update(&g);
    let after = draw(&g, &art, None, &[]);
    assert!(after.px == plain.px);
}

#[test]
fn fog_and_invisibility_hide_marks_flashes_and_ground_effects() {
    let mut g = flat_game(30, 15);
    let id = place(&mut g, 2, "queen", 1, (7, 6))[0];
    g.fighters.get_mut(&id).unwrap().mana = 200_000;
    let mut art = MatchArt::new(&g);
    g.cast(id, "Ensnare", CastTarget::Point(Pos::tile_center(10, 7))).unwrap();
    // (A cast takes effect at its animation's frame: design/cards.md, M7.)
    while g.fighters[&id].casting.is_some() {
        g.step();
    }
    g.fighters.get_mut(&id).unwrap().locked = 20;
    g.step();
    art.update(&g);
    let hidden = draw(&g, &art, Some(1), &[]);
    assert!(hidden.px.iter().all(|&p| p == palette::LOW));
    let visible = draw(&g, &art, Some(2), &[]);
    assert!(visible.px.iter().any(|&p| p == art.effects.of(Hue::Frost)[1]));
    assert!(visible.px[VIEW_H as usize * crate::present::FB_W..].iter().all(|&p| p == palette::LOW));

    let mut g = flat_game(30, 15);
    let wraith = place(&mut g, 1, "wraith", 1, (8, 6))[0];
    let art = MatchArt::new(&g);
    g.players[1].sees_all = true;
    g.cast(wraith, "Cloak", CastTarget::Myself).unwrap();
    while g.fighters[&wraith].invisible.is_none() {
        g.step();
    }
    g.fighters.get_mut(&wraith).unwrap().matrix = Some((10_000, 24));
    assert!(draw(&g, &art, Some(2), &[]).px.iter().all(|&p| p == palette::LOW));
}

#[test]
fn ground_cloud_expires_while_the_unit_stays_slowed() {
    let mut g = flat_game(30, 15);
    let queen = place(&mut g, 2, "queen", 1, (4, 6))[0];
    let target = place(&mut g, 1, "marine", 1, (10, 6))[0];
    g.fighters.get_mut(&queen).unwrap().mana = 200_000;
    g.fighters.get_mut(&target).unwrap().cooldowns.fill(999);
    g.order_hold(&[target, queen]);
    let mut art = MatchArt::new(&g);
    let aim = g.world.unit(target).unwrap().pos;
    g.cast(queen, "Ensnare", CastTarget::Point(aim)).unwrap();
    for _ in 0..6 {
        g.step();
    }
    art.update(&g);
    let during = draw(&g, &art, None, &[]);
    let (x, y) = point(aim);
    let under = |fb: &Framebuffer| {
        (x - 50..=x + 50).any(|i| (y + 35..=y + 65).any(|j| fb.get(i as usize, j as usize) != palette::LOW))
    };
    assert!(under(&during));
    for _ in 0..20 {
        g.step();
    }
    art.update(&g);
    assert!(!under(&draw(&g, &art, None, &[])));
    assert!(g.fighter(target).unwrap().slow.is_some());
}

#[test]
fn detection_uses_actual_sight_and_only_appears_on_selection() {
    let mut g = flat_game(36, 22);
    let id = place(&mut g, 2, "overlord", 1, (14, 6))[0];
    let u = g.world.unit(id).unwrap();
    let art = MatchArt::new(&g);
    let (x, y) = point(u.pos);
    let edge = (x + pixels(g.sight(2, u.kind))) as usize;
    assert_eq!(draw(&g, &art, None, &[]).get(edge, y as usize), palette::LOW);
    assert_ne!(draw(&g, &art, None, &[id]).get(edge, y as usize), palette::LOW);
    g.fighters.get_mut(&id).unwrap().morph = Some((0, 5));
    assert_eq!(draw(&g, &art, None, &[id]).get(edge, y as usize), palette::LOW);
}

#[test]
fn building_auras_need_a_complete_selected_detector() {
    let mut g = flat_game(40, 24);
    let kind = g.building_kind_index(0, "missile_turret").unwrap();
    let id = g.add_building(kind, 1, 12, 5, false);
    let art = MatchArt::new(&g);
    let shows = |g: &Game, selected: &[u32]| {
        let mut fb = Framebuffer::new();
        fb.px.fill(palette::LOW);
        art.draw_selected(&mut fb, g, Camera { x: 0, y: 0 }, None, &[], selected);
        fb.px.iter().any(|&c| c != palette::LOW)
    };
    assert!(!shows(&g, &[id]));
    g.buildings.iter_mut().find(|b| b.id == id).unwrap().complete = true;
    assert!(!shows(&g, &[]));
    assert!(shows(&g, &[id]));
}

#[test]
fn research_mark_is_specific_to_the_selected_recipient() {
    let mut g = flat_game(30, 15);
    let id = place(&mut g, 1, "marine", 1, (8, 6))[0];
    let art = MatchArt::new(&g);
    let plain = draw(&g, &art, None, &[]);
    let selected = draw(&g, &art, None, &[id]);
    g.players[1].research.insert("infantry_weapons".into(), 1);
    assert!(selected.px == draw(&g, &art, None, &[id]).px);
    g.players[0].research.insert("infantry_weapons".into(), 1);
    assert!(plain.px == draw(&g, &art, None, &[]).px);
    assert!(selected.px != draw(&g, &art, None, &[id]).px);
}

#[test]
fn regeneration_needs_both_a_positive_rate_and_missing_health() {
    let mut g = flat_game(30, 15);
    let id = place(&mut g, 2, "zergling", 1, (8, 6))[0];
    let kind = g.world.unit(id).unwrap().kind;
    let mut art = MatchArt::new(&g);
    let gain = g.combat_kinds[kind].regen;
    assert!(gain > 0);
    art.tick = 1 + (32 - id as u64 * 7 % 32);
    let full = draw(&g, &art, None, &[]);
    g.combat_kinds[kind].regen = 0;
    assert!(full.px == draw(&g, &art, None, &[]).px);
    g.fighters.get_mut(&id).unwrap().hp -= 10_000;
    let hurt = draw(&g, &art, None, &[]);
    g.combat_kinds[kind].regen = gain;
    assert!(hurt.px != draw(&g, &art, None, &[]).px);
}

#[test]
fn worker_glint_matches_the_carried_resource() {
    let mut g = flat_game(30, 15);
    let id = place(&mut g, 1, "scv", 1, (8, 6))[0];
    let mut art = MatchArt::new(&g);
    art.looks.get_mut(&id).unwrap().work = Some(0);
    for (resource, colour) in [(Resource::Matter, palette::MATTER), (Resource::Energy, palette::ENERGY)] {
        let phase = autorts_sim::game::GatherPhase::Harvesting;
        g.tasks.insert(id, Task::Gather { resource, node: None, phase });
        let mut fb = Framebuffer::new();
        let cam = Camera { x: 0, y: 0 };
        Layer { art: &art, game: &g, cam, player: None, fb: &mut fb }.marks(
            g.world.unit(id).unwrap(),
            &art.looks[&id],
            false,
        );
        assert!(fb.px.contains(&colour));
    }
}

/// A unit turning invisible: the veil comes down over it for its owner, who goes on seeing its
/// outline and its team band; its enemy sees it go where it stood, wherever it walks from
/// there, and then nothing; and once it's seen again it's whole for both.
#[test]
fn a_veil_comes_down_over_a_unit_and_its_enemy_only_sees_it_go() {
    let mut g = flat_game(30, 15);
    let id = place(&mut g, 1, "wraith", 1, (8, 6))[0];
    for p in g.players.iter_mut() {
        p.sees_all = true;
    }
    let mut art = MatchArt::new(&g);
    g.step();
    art.update(&g);
    let drawn = |fb: &Framebuffer| -> Vec<usize> { (0..fb.px.len()).filter(|&i| fb.px[i] != palette::LOW).collect() };
    let veil = art.effects.veil()[1];
    let rim = |fb: &Framebuffer| fb.px.iter().filter(|&&c| c == veil).count();
    let whole = drawn(&draw(&g, &art, Some(2), &[]));
    g.cast(id, "Cloak", CastTarget::Myself).unwrap();
    while !g.invisible(id) {
        g.step();
        art.update(&g);
    }
    let at = art.looks[&id].pos;
    g.order_move_units(&[id], Pos { x: 20 * 32 * SUB, y: 6 * 32 * SUB });
    let mut left = usize::MAX;
    for _ in 1..super::super::VEIL_FALLS {
        let seen = drawn(&draw(&g, &art, Some(2), &[]));
        assert!(!seen.is_empty() && seen.len() <= left, "the enemy sees it going");
        let columns = seen.iter().map(|i| (i % crate::present::FB_W) as f32);
        assert!(columns.clone().all(|x| (x - at.0).abs() < 60.0), "where it stood");
        left = seen.len();
        g.step();
        art.update(&g);
    }
    for _ in 0..3 {
        g.step();
        art.update(&g);
    }
    assert!((art.looks[&id].pos.0 - at.0).abs() > 8.0, "it has gone on");
    assert!(drawn(&draw(&g, &art, Some(2), &[])).is_empty(), "and nothing shows where");
    let own = draw(&g, &art, Some(1), &[]);
    assert!(rim(&own) > 20, "its owner sees its outline");
    assert!(drawn(&own).len() * 5 < whole.len() * 4, "with little of the rest");
    g.cast(id, "Cloak", CastTarget::Myself).unwrap();
    for _ in 0..super::super::VEIL_LIFTS + 1 {
        g.step();
        art.update(&g);
    }
    for p in [1, 2] {
        assert_eq!(rim(&draw(&g, &art, Some(p), &[])), 0, "seen again, it's whole");
    }
}

/// The new abilities (design/cards.md, N) each show something the plain unit doesn't: a paid
/// attack's trail and its hit, a drink's flecks, a blink's two ends, burnt mana and a raise's
/// mark.
#[test]
fn the_new_abilities_are_drawn() {
    use autorts_sim::fights::game_changed;
    let count = |art: &MatchArt, fb: &Framebuffer, hue: Hue| fb.px.iter().filter(|&&p| p == art.effects.of(hue)[1]).count();
    let cast = |ability: &str, name: &str, aim: Option<CastTarget>, hue: Hue| {
        let mut g = game_changed(30, 15, |f| {
            for u in f.units.iter_mut().filter(|u| u.id == "marine" || u.id == "hydralisk") {
                u.mana = Some(autorts_sim::data::Mana { start: 100.0, max: 100.0, regen: 0.0 });
                u.abilities = if u.id == "marine" { vec![toml::from_str(ability).unwrap()] } else { Vec::new() };
            }
        });
        let m = place(&mut g, 1, "marine", 1, (7, 6))[0];
        let foe = place(&mut g, 2, "hydralisk", 1, (10, 6))[0];
        g.fighters.get_mut(&foe).unwrap().cooldowns.fill(9999);
        g.fighters.get_mut(&m).unwrap().hp /= 2;
        g.order_hold(&[m, foe]);
        g.step();
        let mut art = MatchArt::new(&g);
        art.update(&g);
        let before = count(&art, &draw(&g, &art, None, &[]), hue);
        if let Some(aim) = aim {
            let aim = if matches!(aim, CastTarget::Unit(_)) { CastTarget::Unit(foe) } else { aim };
            g.cast(m, name, aim).unwrap();
        }
        let mut most = 0;
        for _ in 0..48 {
            g.step();
            art.update(&g);
            most = most.max(count(&art, &draw(&g, &art, None, &[]), hue));
        }
        assert!(most > before + 3, "{name}: {before} to {most}");
    };
    cast("kind = \"enhanced_attack\"\nname = \"Pierce\"\nmana_cost = 5\ndamage_percent = 40", "Pierce", None, Hue::Pulse);
    cast("kind = \"enhanced_attack\"\nname = \"Edge\"\nhealth_cost = 1\ndamage_percent = 40", "Edge", None, Hue::Stim);
    cast("kind = \"enhanced_attack\"\nname = \"Gorge\"\neffects = [{ kind = \"lifelink\", percent = 40 }]", "Gorge", None, Hue::Life);
    cast("kind = \"blink\"\nname = \"Leap\"\nmana_cost = 10\nrange = 4\ncooldown = 1", "Leap", Some(CastTarget::Point(Pos::tile_center(5, 8))), Hue::Void);
    cast("kind = \"mana_burn\"\nname = \"Burn\"\nmana_cost = 10\nrange = 6\namount = 40\ncooldown = 1", "Burn", Some(CastTarget::Unit(0)), Hue::Fire);
    cast("kind = \"mana_burn\"\nname = \"Burn\"\nmana_cost = 10\nrange = 6\namount = 40\ncooldown = 1", "Burn", Some(CastTarget::Unit(0)), Hue::Pulse);
    cast("kind = \"buff\"\nname = \"Rally\"\non = \"area\"\nradius = 3\nmana_cost = 10\nduration = 5\ncooldown = 1\nraises = { damage_percent = 25 }", "Rally", Some(CastTarget::Myself), Hue::Power);
}

/// Burnt mana comes off a mana bar over whoever lost it (Henry, 2026-12-21: "it's not clear
/// that the toad is _losing_ mana"): from what it had down to what it has, then the bar goes.
#[test]
fn burnt_mana_drains_off_a_bar() {
    let mut g = autorts_sim::fights::game_changed(30, 15, |f| {
        for u in f.units.iter_mut().filter(|u| u.id == "marine" || u.id == "hydralisk") {
            u.mana = Some(autorts_sim::data::Mana { start: 60.0, max: 100.0, regen: 0.0 });
            u.abilities = Vec::new();
            if u.id == "marine" {
                u.abilities = vec![toml::from_str("kind = \"mana_burn\"\nname = \"Burn\"\nmana_cost = 10\nrange = 6\namount = 40\ncooldown = 9").unwrap()];
            }
        }
    });
    let m = place(&mut g, 1, "marine", 1, (7, 6))[0];
    let foe = place(&mut g, 2, "hydralisk", 1, (11, 6))[0];
    for id in [m, foe] {
        g.fighters.get_mut(&id).unwrap().cooldowns.fill(9999);
    }
    g.order_hold(&[m, foe]);
    g.step();
    let mut art = MatchArt::new(&g);
    g.cast(m, "Burn", CastTarget::Unit(foe)).unwrap();
    while g.fighter(foe).unwrap().mana == 60_000 {
        g.step();
    }
    let mut seen: Vec<(usize, usize)> = Vec::new();
    for _ in 0..30 {
        art.update(&g);
        let fb = draw(&g, &art, None, &[]);
        let u = g.world.unit(foe).unwrap();
        let (x, y) = point(u.pos);
        let w = 2 * art.kinds[u.kind].ring.0;
        let s = &art.set.units[art.kinds[u.kind].sprite];
        let row = y - s.stand[art.looks[&foe].facing].ay.round() as i32 - 2;
        let count = |hues: &[Index]| (x - w / 2 + 1..x + w / 2 - 1).filter(|&i| hues.contains(&fb.get(i as usize, row as usize))).count();
        seen.push((count(&[art.effects.of(Hue::Pulse)[1]]), count(&[art.effects.of(Hue::Fire)[1], art.effects.of(Hue::Fire)[3]])));
        g.step();
    }
    let inside = 2 * art.kinds[g.world.unit(foe).unwrap().kind].ring.0 as usize - 2;
    let blue = inside * 20 / 100;
    // (The fire and the drops pass over it at first, so the middle of it is what's counted.)
    assert_eq!(seen[12].0, blue, "{seen:?}");
    assert!(seen[12].1 > 0 && seen[12].1 < inside * 40 / 100, "{seen:?}");
    assert_eq!(seen[20], (blue, 0), "{seen:?}");
    assert_eq!(seen[29], (0, 0), "{seen:?}");
}
