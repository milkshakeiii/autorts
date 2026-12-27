use super::*;
use crate::sprites::{FIRST_INDEX, GLOW_FIRST, OWN_FIRST, Part};
use autorts_sim::fights::{DINOSAURS, fight_game, flat_game, game_drawn_as, place};
use autorts_sim::opening::{demo_openings, step as opening_step};

#[test]
fn each_kind_is_drawn_as_its_sprite_in_its_sides_colours() {
    let g = Game::demo();
    let art = MatchArt::new(&g);
    let set = SpriteSet::shared();
    let name = |id: &str| {
        let k = g.world.kind_index(id).unwrap();
        (set.units[art.kinds[k].sprite].name.as_str(), art.kinds[k].air)
    };
    assert_eq!(name("scv"), ("beetle1", false));
    assert_eq!(name("drone"), ("beetle1", false));
    assert_eq!(name("siege_tank"), ("megabeast", false));
    let muta = g.world.kind_index("mutalisk").unwrap();
    assert!(art.kinds[muta].air && set.units[art.kinds[muta].sprite].flies());
    // With no team colours chosen, player 1 is red and player 2 blue: their bands, their
    // buildings and their marks on the minimap.
    let pal = art.palette();
    for (side, team) in [colors::TEAM[0].1, colors::TEAM[1].1].into_iter().enumerate() {
        for (i, shade) in colours::band(side).zip(colors::team_band(team)) {
            assert_eq!(pal.rgb(i as Index), shade);
        }
        assert_eq!(pal.rgb(BY_SIDE[side]), team);
    }
    // A unit's team band is its side's, exactly; nothing else is drawn in the colours a match
    // sets by side.
    let scv = g.world.kind_index("scv").unwrap();
    for side in 0..2 {
        let t = &art.tables[art.kinds[scv].table[side]];
        for (k, i) in colours::band(side).enumerate() {
            assert_eq!(t[TEAM_FIRST + k] as usize, i);
        }
        for (i, e) in t.iter().enumerate().skip(FIRST_INDEX) {
            assert!(!BY_SIDE.contains(e) && !(8..16).contains(e), "{i}");
        }
    }
}

/// Every creature and building in a drafted match is drawn close to how it'd look with a
/// palette of its own: the average part is within 3 in Lab, where 2 or so can just be told
/// apart, and no part is far off.
#[test]
fn a_drafted_match_is_drawn_near_its_arts_colours() {
    use autorts_sim::cards::{self, Deck};
    let (_, map, resources) = autorts_sim::game::MAPS[0];
    for seed in 0..6 {
        let team = |n: u64| cards::faction(&Deck::drafted(n)).unwrap();
        let g = Game::on_map_with(map, resources, vec![team(2 * seed), team(2 * seed + 1)], &[0, 1]).unwrap();
        let mut shown = Shown::default();
        show(&mut shown, &worn(&g), &buildings::chosen(&g), true);
        let off = Colours::of(&shown).off(&shown);
        let (mean, worst) = (off.iter().sum::<f32>() / off.len() as f32, off.iter().copied().fold(0.0, f32::max));
        println!("decks {} and {}: {} parts, {mean:.2} off on average, {worst:.2} at worst", 2 * seed, 2 * seed + 1, off.len());
        assert!(mean < 3.0 && worst < 7.0, "{seed}: {mean} {worst}");
    }
}

/// A creature's team band and its light are the team's exactly, on either side, whichever
/// creature it is and whatever else is on the screen.
#[test]
fn team_bands_and_lights_are_exact() {
    let set = SpriteSet::shared();
    let skins = [Some([50; 3]), Some([200; 3])];
    let mut shown = Shown::default();
    for u in 0..set.units.len() {
        shown.sprite(u, skins);
    }
    let c = Colours::of(&shown);
    let mut lights = BTreeSet::new();
    for &(name, team) in &colors::TEAM {
        let glow = colors::team_glow(team).unwrap();
        assert!(lights.insert(glow), "{name}");
        let mut pal = Palette::debug();
        c.set(&mut pal, [team, colors::TEAM[0].1]);
        for palette in 0..set.palettes.len() {
            let t = c.table(palette, skins, 0);
            for (k, shade) in colors::team_band(team).into_iter().enumerate() {
                assert_eq!(pal.rgb(t[TEAM_FIRST + k]), shade, "{name} band {k}");
            }
            for (k, shade) in glow.into_iter().enumerate() {
                assert_eq!(pal.rgb(t[GLOW_FIRST + k]), shade, "{name} light {k}");
            }
            let red = c.table(palette, skins, 1);
            assert_eq!(pal.rgb(red[TEAM_FIRST]), colors::team_band(colors::TEAM[0].1)[0]);
            assert_eq!(pal.rgb(red[GLOW_FIRST]), colors::team_glow(colors::TEAM[0].1).unwrap()[0]);
        }
    }
}

/// A new creature costs those already there nothing: a screen's colours are its own creatures'
/// alone, and going back to one finds the same ones.
#[test]
fn a_screens_colours_are_fitted_to_what_it_shows() {
    let alone = |name: &str| {
        let mut shown = Shown::default();
        shown.form(name, [None; 2]);
        (Colours::of(&shown), shown)
    };
    let (raptor, shown) = alone("raptor");
    let off = raptor.off(&shown);
    assert!(off.iter().all(|&o| o < 1.5), "{off:?}");
    let (ostrich, _) = alone("ostrich");
    assert!(!Arc::ptr_eq(&raptor, &ostrich));
    assert!(Arc::ptr_eq(&raptor, &alone("raptor").0));
    // The cards' skins are exact on every screen: their swatches are drawn in them.
    let pal = raptor.screen(1);
    for (i, (name, main, shade)) in colors::CARD_SKINS.iter().enumerate() {
        let (m, s) = card_skin_index(i);
        assert_eq!((pal.rgb(m), pal.rgb(s)), (*main, *shade), "{name}");
        assert_eq!(colors::skin_entries(Some(name)), (m, s));
    }
}

#[test]
fn chosen_team_colours_and_skins_are_worn() {
    let mut g = Game::demo();
    g.factions[0].faction.team_color = Some("teal".into());
    g.factions[1].faction.team_color = Some("teal".into());
    let scv = g.world.kind_index("scv").unwrap();
    let id = g.world.kinds[scv].id.clone();
    let def = g.factions[0].units.iter_mut().find(|u| u.id == id).unwrap();
    def.skin = Some("jade".into());
    let art = MatchArt::new(&g);
    let pal = art.palette();
    // The same colour on both sides: the second side's goes to blue.
    assert_eq!(pal.rgb(palette::UNIT_1), colors::TEAM[2].1);
    assert_eq!(pal.rgb(palette::UNIT_2), colors::TEAM[1].1);
    // Both units wear beetle1: one's shell is jade, shaded as drawn, the other's as drawn.
    let drone = g.world.kind_index("drone").unwrap();
    assert_eq!(art.kinds[scv].sprite, art.kinds[drone].sprite);
    let (chosen, original) = (art.table_of(scv, 1), art.table_of(drone, 2));
    let set = SpriteSet::shared();
    let own = &set.palettes[set.units[art.kinds[scv].sprite].palette];
    let (jade, top) = (colors::SKINS[6].1, own.top(Part::Main));
    let far = |table: &Table, skin: Option<Rgb>| {
        let shell = own.colours.iter().enumerate().filter(|(_, c)| c.part == Part::Main);
        let (mut sum, mut all) = (0.0, 0.0);
        for (k, c) in shell {
            let want = skin.map_or(c.rgb, |s| colors::shade(s, c.shade, top));
            sum += d2(lab(pal.rgb(table[OWN_FIRST + k])), lab(want)).sqrt() * c.weight;
            all += c.weight;
        }
        sum / all
    };
    assert!(far(chosen, Some(jade)) < 5.0 && far(original, None) < 5.0, "{} {}", far(chosen, Some(jade)), far(original, None));
    assert!(far(chosen, None) > 20.0 && far(original, Some(jade)) > 20.0, "{} {}", far(chosen, None), far(original, Some(jade)));
}

/// Steps a game a tick, and its art with it.
fn step(g: &mut Game, art: &mut MatchArt) {
    g.step();
    art.update(g);
}

#[test]
fn a_walker_faces_where_it_goes_walks_and_stands_when_it_gets_there() {
    let mut g = flat_game(30, 20);
    let id = place(&mut g, 1, "zergling", 1, (5, 10))[0];
    let mut art = MatchArt::new(&g);
    g.order_move_units(&[id], Pos::tile_center(20, 10));
    let mut phases = BTreeSet::new();
    for _ in 0..30 {
        step(&mut g, &mut art);
        let l = &art.looks[&id];
        let walk = &art.set.units[art.kinds[l.kind].sprite].walk[l.facing];
        phases.insert(l.phase as usize % walk.len());
    }
    let l = &art.looks[&id];
    assert_eq!((l.facing, l.still), (2, 0), "east, walking");
    assert!(phases.len() >= 4, "its walk plays: {phases:?}");
    for _ in 0..10 * 24 {
        step(&mut g, &mut art);
    }
    let l = &art.looks[&id];
    assert!(l.still >= STAND_AFTER && l.phase == 0.0);
    assert!(std::ptr::eq(art.frame(l), &art.set.units[art.kinds[l.kind].sprite].stand[2]));
    // And back west.
    g.order_move_units(&[id], Pos::tile_center(5, 10));
    for _ in 0..30 {
        step(&mut g, &mut art);
    }
    assert_eq!(art.looks[&id].facing, 6);
}

/// The sauropod's 16 poses still cover 26.4 px. Halving movement speed doubles
/// the time to walk that distance without changing which pose is drawn there.
#[test]
fn the_sauropod_walks_all_sixteen_poses_by_distance() {
    let map = vec![".".repeat(32); 24].join("\n");
    for ticks_per_pixel in [1, 2] {
        let mut g = game_drawn_as(&map, &[("marine", "sauropod")]);
        let kind = g.world.kind_index("marine").unwrap();
        g.world.kinds[kind].speed = SUB / ticks_per_pixel;
        let id = place(&mut g, 1, "marine", 1, (5, 12))[0];
        let mut art = MatchArt::new(&g);
        g.order_move_units(&[id], Pos::tile_center(20, 12));
        for distance in 1..=28 {
            for _ in 0..ticks_per_pixel {
                step(&mut g, &mut art);
            }
            let look = &art.looks[&id];
            let sprite = &art.set.units[art.kinds[look.kind].sprite];
            let pose = (distance as f32 / 1.65) as usize % 16;
            assert!(std::ptr::eq(art.frame(look), &sprite.walk[look.facing][pose]), "at {distance} px");
        }
    }
}

/// The sim lands each attack at its animation's strike or launch frame (Henry, 2026-12-10:
/// "bound to the art"); as drawn, the attack shows that frame on that tick.
#[test]
fn attacks_show_their_strike_frame_as_they_land() {
    for fight in [0, 1, 3] {
        let mut g = fight_game(fight).unwrap();
        let mut art = MatchArt::new(&g);
        let mut checked = 0;
        for _ in 0..40 * 24 {
            // The attacks due this tick, before it's played.
            let due: Vec<(u32, u64)> = g.fighters.iter().flat_map(|(id, f)| f.swings.iter().filter(|s| s.at == g.world.tick).map(move |s| (*id, s.started))).collect();
            step(&mut g, &mut art);
            for (id, started) in due {
                let Some(l) = art.looks.get(&id) else { continue };
                let a = l.act.unwrap_or_else(|| panic!("fight {fight}: unit {id} isn't attacking as its attack lands"));
                assert_eq!(a.started, started);
                assert_eq!(a.frame(art.clock()), a.at_frame as usize, "fight {fight}");
                let s = &art.set.units[art.kinds[l.kind].sprite];
                assert!(a.at_frame as usize >= 1 && (a.at_frame as usize) < attack_frames(s, art.kinds[l.kind].air, a.kind)[l.facing].len());
                checked += 1;
            }
            if g.winner().is_some() {
                break;
            }
        }
        assert!(checked >= 10, "fight {fight}: only {checked} attacks seen landing");
    }
}

/// Projectiles leave from where the thrower's art launches them, fly to their targets, and
/// land in their impacts; the dead lie where they died.
#[test]
fn shots_fly_and_land_and_the_dead_lie_where_they_died() {
    // Marines (the 1x1, throwing stones) against Zerglings; Siege Tanks (the Megabeast,
    // lobbing crystals) against Hydralisks.
    for fight in [0, 1] {
        let mut g = fight_game(fight).unwrap();
        let mut art = MatchArt::new(&g);
        let (mut shots, mut hits, mut bodies) = (0, 0, 0);
        let lost = |g: &Game| g.players.iter().map(|p| p.lost).sum::<u32>();
        for _ in 0..40 * 24 {
            let before: BTreeSet<ShotKey> = art.shots.keys().copied().collect();
            let lost_before = lost(&g);
            let alive: BTreeMap<u32, Pos> = g.world.units.iter().map(|u| (u.id, u.pos)).collect();
            step(&mut g, &mut art);
            for (key, a) in art.shots.iter().filter(|(k, _)| !before.contains(k)) {
                shots += 1;
                // It leaves beside its thrower, above the ground.
                let from = px(alive[&key.0]);
                assert!((a.start.0 - from.0).hypot(a.start.1 - from.1) < 45.0 && a.lift > 0.0, "fight {fight}");
                let (_, lift, _) = art.place(a, art.clock());
                assert!((lift - a.lift).abs() < 1.0, "it starts at its launch height");
                if let Some((x, y)) = art.target_pixel(&g, key.2) {
                    let (end, up, _) = art.place(a, a.arrives);
                    assert!((end.0 - x as f32 - a.scatter.0).abs() < 1e-3);
                    assert!((end.1 - up - y as f32 - a.scatter.1).abs() < 1e-3);
                }
            }
            // Each that's landed plays its impact.
            let landed = before.iter().filter(|k| !art.shots.contains_key(k)).count();
            hits += landed;
            if landed > 0 {
                assert!(art.hits.iter().any(|h| h.started + 1 >= art.clock()), "fight {fight}");
            }
            // A body for each unit lost, where it was.
            let died = (lost(&g) - lost_before) as usize;
            bodies += died;
            let new: Vec<&Body> = art.bodies.iter().filter(|b| b.died == art.clock()).collect();
            assert_eq!(new.len(), died, "fight {fight}");
            for b in new {
                assert!(alive.values().any(|p| (px(*p).0 - b.pos.0).hypot(px(*p).1 - b.pos.1) < 8.0));
            }
            if g.winner().is_some() {
                break;
            }
        }
        assert!(shots >= 10 && hits >= 10, "fight {fight}: {shots} shots, {hits} landed");
        assert!(bodies >= 3, "fight {fight}: {bodies} died");
    }
}

#[test]
fn body_fades_in_place_over_the_last_half_second() {
    let map = vec![".".repeat(30); 20].join("\n");
    let mut g = game_drawn_as(&map, &[("marine", "bullfrog")]);
    place(&mut g, 1, "marine", 1, (6, 7));
    let mut art = MatchArt::new(&g);
    g.world.units.clear();
    g.players.iter_mut().find(|p| p.id == 1).unwrap().lost += 1;
    g.world.tick += 1;
    art.update(&g);
    let b = &art.bodies[0];
    let set = art.set;
    let death = &set.units[art.kinds[b.kind].sprite].death[b.facing];
    let last = death.last().unwrap();
    let end = death.len() as u64 * TICKS_PER_SECOND as u64 / ACT_FPS + BODY_LIES;
    let left = (b.pos.0 - last.ax).round() as i32;
    let top = (b.pos.1 - last.ay).round() as i32;
    let mut draw = |remaining: u64, pan: i32| {
        g.world.tick = 1 + end - remaining;
        art.update(&g);
        let mut fb = Framebuffer::new();
        art.draw(&mut fb, &g, Camera { x: left + pan, y: top }, None, &[]);
        fb
    };
    let full = draw(TICKS_PER_SECOND as u64 / 2, 0);
    let half = draw(TICKS_PER_SECOND as u64 / 4, 0);
    let clipped = draw(TICKS_PER_SECOND as u64 / 4, 1);
    let mut pixels = 0;
    for y in 0..last.h {
        for x in 0..last.w {
            let i = full.get(x, y);
            assert_eq!(i != 0, set.pixel(last, x, y) != 0);
            pixels += usize::from(i != 0);
            assert_eq!(half.get(x, y), if (x + y) % 2 == 0 { i } else { 0 });
            if x > 0 {
                assert_eq!(clipped.get(x - 1, y), half.get(x, y));
            }
        }
    }
    assert!(pixels > 0);
    assert!(draw(1, 0).px.iter().any(|&i| i != 0));
    assert!(draw(0, 0).px.iter().all(|&i| i == 0));
    assert!(art.bodies.is_empty());
}

/// Drones used up by their buildings go without dying: in the openings, no bodies.
#[test]
fn workers_used_up_by_their_buildings_leave_no_bodies() {
    let mut g = Game::demo();
    let mut openings = demo_openings();
    let mut art = MatchArt::new(&g);
    let mut gone = 0;
    for _ in 0..4 * 60 * 24 {
        let before = g.world.units.len();
        opening_step(&mut g, &mut openings);
        art.update(&g);
        gone += before.saturating_sub(g.world.units.len());
        assert!(art.bodies.is_empty());
    }
    assert!(gone >= 1, "a drone became a building");
}

#[test]
fn shadows_follow_visibility_in_life_and_death() {
    let map = vec![".".repeat(32); 16].join("\n");
    for (kind, sprite) in [("marine", "sauropod"), ("guardian", "pterosaur_air")] {
        let mut g = game_drawn_as(&map, &[(kind, sprite)]);
        let id = place(&mut g, 2, kind, 1, (6, 6))[0];
        let mut art = MatchArt::new(&g);
        let draw = |g: &Game, art: &MatchArt, player| {
            let mut fb = Framebuffer::new();
            fb.px.fill(palette::LOW);
            art.draw(&mut fb, g, Camera { x: 0, y: 0 }, player, &[]);
            fb
        };
        let shown = draw(&g, &art, Some(2));
        let f = art.frame(&art.looks[&id]);
        let (x, y) = art.looks[&id].pos;
        let right = (x - f.ax).round() as usize + f.w;
        let bottom = (y - f.ay).round() as usize + f.h;
        assert!(shown.px.iter().enumerate().any(|(i, &p)| {
            p != palette::LOW && (i % FB_W >= right || i / FB_W >= bottom)
        }), "{sprite}");
        assert!(draw(&g, &art, Some(1)).px.iter().all(|&p| p == palette::LOW));
        g.world.units[0].hidden = true;
        assert!(draw(&g, &art, None).px.iter().all(|&p| p == palette::LOW));
        g.world.units[0].hidden = false;
        g.world.units.clear();
        g.players.iter_mut().find(|p| p.id == 2).unwrap().lost += 1;
        g.world.tick += 1;
        art.update(&g);
        let dead = draw(&g, &art, None);
        let body = &art.bodies[0];
        let f = art.body_frame(body);
        let mut expected = Framebuffer::new();
        expected.px.fill(palette::LOW);
        let table = art.kinds[body.kind].table[side(body.owner)];
        art.blit(&mut expected, f, (x - f.ax).round() as i32, (y - f.ay).round() as i32, table);
        assert!(dead.px != expected.px, "the first death pose casts a shadow for {sprite}");
        assert!(draw(&g, &art, Some(1)).px.iter().all(|&p| p == palette::LOW));
    }
}

#[test]
fn death_shadows_follow_the_raptor_and_disappear_with_the_sprite() {
    let map = vec![".".repeat(32); 16].join("\n");
    // The pterosaur ends clear facing south and with a few visible pixels facing east.
    for (sprite, facing) in [
        ("raptor", 2), ("treefrog_air", 2), ("pterosaur_air", 0), ("pterosaur_air", 2), ("robot2_air", 2),
    ] {
        let kind = if sprite == "raptor" { "marine" } else { "guardian" };
        let mut g = game_drawn_as(&map, &[(kind, sprite)]);
        let id = place(&mut g, 1, kind, 1, (8, 6))[0];
        let mut art = MatchArt::new(&g);
        art.looks.get_mut(&id).unwrap().facing = facing;
        g.world.units.clear();
        g.players.iter_mut().find(|p| p.id == 1).unwrap().lost += 1;
        g.world.tick += 1;
        art.update(&g);
        let b = &art.bodies[0];
        let (x, y) = b.pos;
        let end = b.remove_at;
        let set = art.set;
        let k = &art.kinds[b.kind];
        let s = &set.units[k.sprite];
        let last = (if k.air { &s.air_death[facing] } else { &s.death[facing] }).last().unwrap();
        let mut draw = |tick| {
            g.world.tick = tick + 1;
            art.update(&g);
            let mut fb = Framebuffer::new();
            fb.px.fill(palette::LOW);
            art.draw(&mut fb, &g, Camera { x: 0, y: 0 }, None, &[]);
            fb
        };
        let first = draw(0);
        let full = draw(end - TICKS_PER_SECOND as u64 / 2);
        assert!(first.px.iter().any(|&i| i != palette::LOW));
        let half = draw(end - TICKS_PER_SECOND as u64 / 4);
        assert!(draw(end).px.iter().all(|&i| i == palette::LOW));
        if set.outline(last).is_empty() {
            assert!(full.px.iter().all(|&p| p == palette::LOW), "{sprite} leaves no shadow in midair");
            continue;
        }
        let left = (x - last.ax).round() as usize;
        let top = (y - last.ay).round() as usize;
        // The strip below the sprite has only shadow. It changes with the pose.
        let strip = (top + last.h) * FB_W;
        assert!(full.px[strip..].iter().any(|&i| i != palette::LOW));
        assert!(full.px[strip..] != first.px[strip..]);
        for (i, &p) in full.px.iter().enumerate() {
            let keep = (i % FB_W + i / FB_W) % 2 == (left + top) % 2;
            assert_eq!(half.px[i], if keep { p } else { palette::LOW });
        }
    }
}

/// A frame of a fight shows both sides' units in their team colours, and only what a player
/// can see under fog.
#[test]
fn a_frame_shows_the_units_in_their_colours() {
    let mut g = fight_game(0).unwrap();
    let mut art = MatchArt::new(&g);
    for _ in 0..3 * 24 {
        step(&mut g, &mut art);
    }
    let mut cam = Camera { x: 0, y: 0 };
    let (x, y) = autorts_sim::fights::fight_center();
    cam.center_on(x, y, &g.world.map);
    let count = |fb: &Framebuffer, side: usize| fb.px.iter().filter(|&&i| colours::band(side).contains(&(i as usize))).count();
    let mut fb = Framebuffer::new();
    crate::view::draw_match(&mut fb, &g, cam, None, &art, &[]);
    assert!(count(&fb, 0) > 50 && count(&fb, 1) > 50, "{} {}", count(&fb, 0), count(&fb, 1));
    // Clicking on a unit's drawn body picks it.
    let u = g.world.units.iter().find(|u| u.owner == 1).unwrap();
    let f = art.frame(&art.looks[&u.id]);
    let (ux, uy) = px(u.pos);
    let top = (uy - f.ay).round() as i32;
    let hit = (0..f.h).flat_map(|yy| (0..f.w).map(move |xx| (xx, yy))).find(|&(xx, yy)| art.set.pixel(f, xx, yy) != 0 && (yy as i32) < f.h as i32 / 2).unwrap();
    let (wx, wy) = ((ux - f.ax).round() as i32 + hit.0 as i32, top + hit.1 as i32);
    assert!(art.unit_at(&g, wx, wy, 1).is_some());
}

/// Each form's circle in the sim (its manifest's `radius`) is two thirds as wide as its
/// pictures here (Henry, 2026-12-11: "about 2/3rds of the drawn body"), so a sheet redrawn
/// without its manifest's radius redone shows here.
#[test]
fn each_forms_circle_is_two_thirds_as_wide_as_its_pictures() {
    let set = SpriteSet::shared();
    for f in autorts_sim::art::forms() {
        let s = set.units.iter().find(|s| s.name == f.name.trim_end_matches("_air")).unwrap();
        assert_eq!(s.radius(f.air), f.radius as i32, "{}: its manifest says {}, its pictures {}", f.name, f.radius, s.radius(f.air));
    }
}

#[test]
fn single_shots_launch_at_the_drawn_frame_and_land_once() {
    let map = vec![".".repeat(32); 24].join("\n");
    for (name, release) in [
        ("toad", 4), ("axolotl", 4), ("bullfrog", 4), ("treefrog_air", 4), ("salamander", 4), ("caecilian", 4),
        ("robot2", 3), ("robot2_air", 3), ("robot2_buggy", 3), ("robot3", 3), ("giraffe_beetle", 5),
        ("cube_worker", 4), ("oct_skirmisher", 4), ("ico_mage", 4), ("dod_guard", 4), ("tetra_rider_air", 4),
    ] {
        let air = name.ends_with("_air");
        let kind = if air { "guardian" } else { "marine" };
        let mut g = autorts_sim::fights::game_drawn_as(&map, &[(kind, name)]);
        let id = place(&mut g, 1, kind, 1, (10, 12))[0];
        place(&mut g, 2, "zergling", 1, (13, 12));
        g.order_attack_move(&[id], Pos::tile_center(13, 12));
        let mut art = MatchArt::new(&g);
        let mut released = false;
        for _ in 0..50 {
            let due = g.fighters.get(&id).is_some_and(|f| f.swings.iter().any(|s| s.at == g.world.tick));
            step(&mut g, &mut art);
            let mut launched = art.shots.iter().filter(|(key, _)| key.0 == id);
            if !due {
                assert!(launched.next().is_none(), "early shot for {name}");
            } else {
                let (_, shot) = launched.next().unwrap_or_else(|| panic!("no projectile for {name}"));
                assert!(launched.next().is_none(), "multiple shots for {name}");
                let projectile = shot.projectile;
                if name == "giraffe_beetle" {
                    assert_eq!(art.projectiles[projectile].name, "crossbow_bolt");
                } else if name == "cube_worker" {
                    assert_eq!(art.projectiles[projectile].name, "cube_bolt");
                } else if name == "oct_skirmisher" {
                    assert_eq!(art.projectiles[projectile].name, "oct_needle");
                } else if name == "ico_mage" {
                    assert_eq!(art.projectiles[projectile].name, "ico_pulse");
                } else if name == "dod_guard" {
                    assert_eq!(art.projectiles[projectile].name, "dod_shell");
                } else if name == "tetra_rider_air" {
                    assert_eq!(art.projectiles[projectile].name, "tetra_dart");
                }
                let travel = shot.arrives - shot.launched;
                assert!(travel > 0);
                assert_eq!(shot.flame.is_some(), name == "salamander");
                let look = &art.looks[&id];
                let sprite = &art.set.units[art.kinds[look.kind].sprite];
                assert_eq!(sprite.name, name.trim_end_matches("_air"));
                let attack = if air { &sprite.air_attack } else { &sprite.attack };
                assert!(std::ptr::eq(art.frame(look), &attack[look.facing][release]), "{name}");
                let place = if air { sprite.air_launch[look.facing] } else { sprite.launch[look.facing] };
                assert_eq!((place.frame, place.lift), (release, shot.lift), "{name}");
                for tick in 1..=travel {
                    step(&mut g, &mut art);
                    let count = art.hits.iter().filter(|h| h.projectile == projectile).count();
                    assert_eq!(count, usize::from(tick == travel), "{name} tick {tick}");
                }
                released = true;
                break;
            }
        }
        assert!(released, "no ranged release for {name}");
    }
}

/// The triceratops and pterosaur share a bolt picture. Its launch still comes from
/// the individual unit's animation, even when the other form is first in the atlas.
#[test]
fn the_triceratops_launches_one_bolt_from_its_own_frame() {
    let map = vec![".".repeat(32); 24].join("\n");
    let mut g = autorts_sim::fights::game_drawn_as(&map, &[("marine", "triceratops")]);
    let id = place(&mut g, 1, "marine", 1, (10, 12))[0];
    place(&mut g, 2, "zergling", 1, (13, 12));
    g.order_attack_move(&[id], Pos::tile_center(13, 12));
    let mut art = MatchArt::new(&g);
    for _ in 0..50 {
        step(&mut g, &mut art);
        let mut shots = art.shots.iter().filter(|(key, _)| key.0 == id);
        if let Some((_, shot)) = shots.next() {
            assert!(shots.next().is_none());
            assert_eq!(art.projectiles[shot.projectile].name, "bolt");
            let look = &art.looks[&id];
            let sprite = &art.set.units[art.kinds[look.kind].sprite];
            assert_eq!(sprite.name, "triceratops");
            assert_eq!(shot.lift, sprite.launch[look.facing].lift);
            assert!(std::ptr::eq(art.frame(look), &sprite.attack[look.facing][2]));
            return;
        }
    }
    panic!("no triceratops bolt");
}

#[test]
fn the_sauropod_and_two_wheeler_launch_one_shot_at_each_flash() {
    check_alternating_shots("sauropod", "bolt");
    check_alternating_shots("robot1", "pulse");
}

#[test]
fn kentrosaurus_launches_one_quill_on_each_flash() {
    check_alternating_shots("kentrosaurus", "quill");
}

fn check_alternating_shots(name: &str, projectile: &str) {
    let map = vec![".".repeat(32); 24].join("\n");
    let mut g = game_drawn_as(&map, &[("marine", name)]);
    let id = place(&mut g, 1, "marine", 1, (10, 12))[0];
    place(&mut g, 2, "zergling", 1, (13, 12));
    g.order_attack_move(&[id], Pos::tile_center(13, 12));
    let mut art = MatchArt::new(&g);
    let mut next = 0;
    for _ in 0..50 {
        step(&mut g, &mut art);
        if let Some((_, shot)) = art.shots.iter().find(|(key, _)| key.0 == id && key.3 == next) {
            let look = &art.looks[&id];
            let sprite = &art.set.units[art.kinds[look.kind].sprite];
            let place = &sprite.places[look.facing][next as usize];
            assert_eq!(sprite.name, name);
            assert_eq!(art.projectiles[shot.projectile].name, projectile);
            assert_eq!(shot.lift, place.lift);
            assert!(std::ptr::eq(art.frame(look), &sprite.attack[look.facing][place.frame]));
            next += 1;
            if next == 2 {
                return;
            }
        }
    }
    panic!("saw {next} of {name}'s two shots");
}

/// An attack is timed the same whichever way its unit faces (Henry, 2026-12-13: "It's okay
/// to lose a little faithfulness to the animation, the shot timing shouldn't depend on
/// facing"), and the picture keeps up. A Hydralisk is the 2x2 beetle, drawn letting its horn
/// fly at frame 0 facing north, 1 facing east and 2 facing north-east. Facing each of the
/// eight ways its horn leaves as many ticks after its attack starts, and on that tick it
/// shows that facing's own launch frame.
#[test]
fn an_attack_shows_its_own_facings_launch_frame_whenever_the_game_lets_fly() {
    let mut seen = Vec::new();
    for (dx, dy) in [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)] {
        let mut g = flat_game(32, 32);
        let id = place(&mut g, 1, "hydralisk", 1, (16, 16))[0];
        let foe = place(&mut g, 2, "zergling", 1, (16 + 3 * dx, 16 + 3 * dy))[0];
        g.order_hold(&[id]);
        g.order_hold(&[foe]);
        g.order_attack(&[id], Target::Unit(foe));
        let swing = g.combat_kinds[g.world.unit(id).unwrap().kind].attacks[0].swing.clone().unwrap();
        let mut art = MatchArt::new(&g);
        for _ in 0..48 {
            step(&mut g, &mut art);
            let Some((_, shot)) = art.shots.iter().find(|(key, _)| key.0 == id) else { continue };
            let look = &art.looks[&id];
            let sprite = &art.set.units[art.kinds[look.kind].sprite];
            assert_eq!(sprite.name, "beetle2");
            let frame = swing.at[drawn(look.facing)] as usize;
            assert!(std::ptr::eq(art.frame(look), &sprite.attack[look.facing][frame]), "facing {}: not its launch frame {frame}", look.facing);
            seen.push((look.facing, frame, shot.launched - look.act.unwrap().started));
            break;
        }
    }
    // All eight facings, launch frames 0, 1 and 2 among them, and one count of ticks.
    let mut facings: Vec<usize> = seen.iter().map(|s| s.0).collect();
    facings.sort_unstable();
    assert_eq!(facings, [0, 1, 2, 3, 4, 5, 6, 7], "{seen:?}");
    for frame in 0..3 {
        assert!(seen.iter().any(|s| s.1 == frame), "no facing launches at frame {frame}: {seen:?}");
    }
    assert!(seen.iter().all(|s| s.2 == seen[0].2 && s.2 > 0), "ticks from the start to the horn leaving: {seen:?}");
}

/// The dinosaurs in a match (`fights::dinosaur_game`): each kind is drawn as its dinosaur; the
/// ostrich's pellets leave its two wing tips by turns and strike within its spread; the
/// pterosaur's bolts leave its two eyes at once, high up; the raptor's beams are laid while
/// the sim keeps them; and the dead of every kind lie where they died.
#[test]
fn the_dinosaurs_fight_with_bursts_pairs_and_beams() {
    let mut g = autorts_sim::fights::dinosaur_game();
    let mut art = MatchArt::new(&g);
    let set = SpriteSet::shared();
    for (id, sprite, air) in [("marine", "ostrich", false), ("zergling", "raptor", false), ("hydralisk", "raptor", false), ("guardian", "pterosaur", true)] {
        let k = g.world.kind_index(id).unwrap();
        assert_eq!((set.units[art.kinds[k].sprite].name.as_str(), art.kinds[k].air), (sprite, air), "{id}");
    }
    // The pellets' places by thrower and shot's parity; the bolts' by thrower and launch.
    let mut wings: BTreeMap<(u32, u32), BTreeSet<(i32, i32)>> = BTreeMap::new();
    let mut eyes: BTreeMap<(u32, u64), Vec<((f32, f32), f32)>> = BTreeMap::new();
    let (mut pellets, mut beams, mut lit, mut bodies) = (0, BTreeSet::new(), 0, BTreeMap::new());
    for _ in 0..40 * 24 {
        let before: BTreeSet<ShotKey> = art.shots.keys().copied().collect();
        let alive: BTreeMap<u32, Pos> = g.world.units.iter().map(|u| (u.id, u.pos)).collect();
        step(&mut g, &mut art);
        for (key, a) in art.shots.iter().filter(|(k, _)| !before.contains(k)) {
            let from = px(alive[&key.0]);
            match art.projectiles[a.projectile].name.as_str() {
                "pellet" => {
                    pellets += 1;
                    assert!(a.scatter.0.hypot(a.scatter.1) <= 7.0 + 1e-3, "within its spread");
                    assert!((a.start.0 - from.0).abs() < 30.0 && a.lift > 15.0, "from a wing tip");
                    wings.entry((key.0, key.3 % 2)).or_default().insert(((a.start.0 - from.0).round() as i32, a.lift.round() as i32));
                }
                "bolt" => eyes.entry((key.0, key.1)).or_default().push(((a.start.0 - from.0, a.start.1 - from.1), a.lift)),
                other => panic!("{other} thrown"),
            }
        }
        // A beam, while it's held, is laid along its line, its spark at the end.
        for (key, b) in &art.beams {
            beams.insert(*key);
            if art.clock() == b.launched + 1 {
                let mut fb = Framebuffer::new();
                let cam = Camera { x: (b.start.0 as i32 - VIEW_W / 2).max(0), y: (b.start.1 as i32 - VIEW_H / 2).max(0) };
                art.draw_beam(&mut fb, b, art.clock(), cam, 0.0..=1.0);
                let len = (b.aim.0 - b.start.0).abs().max((b.aim.1 - 12.0 - b.rise - (b.start.1 - b.lift)).abs());
                let n = fb.px.iter().filter(|&&i| i != 0).count();
                assert!(n as f32 >= 3.0 * len, "{n} pixels for a beam {len} long");
                lit += 1;
            }
        }
        for b in art.bodies.iter().filter(|b| b.died == art.clock()) {
            *bodies.entry(set.units[art.kinds[b.kind].sprite].name.as_str()).or_insert(0) += 1;
        }
        if g.winner().is_some() {
            break;
        }
    }
    assert!(pellets >= 30, "{pellets} pellets");
    // Each ostrich's even pellets leave one wing tip, its odd ones the other.
    let ostrich = wings.keys().map(|k| k.0).find(|u| wings.contains_key(&(*u, 0)) && wings.contains_key(&(*u, 1))).expect("an ostrich's burst");
    assert!(wings[&(ostrich, 0)].is_disjoint(&wings[&(ostrich, 1)]), "{wings:?}");
    // The bolts: two at once, from two eyes, high up.
    assert!(eyes.len() >= 4, "{} pairs", eyes.len());
    for pair in eyes.values() {
        assert_eq!(pair.len(), 2);
        assert!(pair.iter().all(|(_, lift)| *lift > 70.0));
        assert!((pair[0].0.0 - pair[1].0.0).abs() + (pair[0].1 - pair[1].1).abs() > 2.0, "two eyes: {pair:?}");
    }
    assert!(beams.len() >= 4 && lit >= 4, "{} beams, {lit} seen lit", beams.len());
    assert_eq!(bodies.keys().copied().collect::<Vec<_>>(), ["ostrich", "pterosaur", "raptor"], "{bodies:?}");
}

/// The sim aims everything at a flier at its spot on the ground, under its shadow; as drawn,
/// it's struck on its body. Ostriches' pellets at a pterosaur and at the 1x1 beetle flying
/// come down to the middle of the flier's picture as it lands, and their sparks play there; a
/// raptor's beam at the pterosaur ends there. Pellets against the ground raptor
/// centre their spread on its body too.
#[test]
fn shots_at_a_flier_strike_its_body_not_its_shadow() {
    let mut g = game_drawn_as(&vec![".".repeat(30); 24].join("\n"), &DINOSAURS);
    let ptero = place(&mut g, 2, "guardian", 1, (11, 5))[0];
    let beetle = place(&mut g, 2, "mutalisk", 1, (11, 12))[0];
    let raptor = place(&mut g, 2, "zergling", 1, (11, 19))[0];
    g.order_hold(&[ptero, beetle, raptor]);
    for (target, kind, y) in [(ptero, "marine", 5), (ptero, "hydralisk", 8), (beetle, "marine", 12), (raptor, "marine", 19)] {
        let ids = place(&mut g, 1, kind, 1, (7, y));
        g.order_attack(&ids, Target::Unit(target));
    }
    let mut art = MatchArt::new(&g);
    let set = SpriteSet::shared();
    let flier = |id: u32| set.units[art.kinds[art.looks[&id].kind].sprite].name.clone();
    assert_eq!((flier(ptero).as_str(), flier(beetle).as_str(), flier(raptor).as_str()), ("pterosaur", "beetle1", "raptor"));
    // How high over its spot a flier's picture's middle is now, and how tall its picture is.
    let body = |art: &MatchArt, id: u32| {
        let f = art.frame(&art.looks[&id]);
        (f.ay - f.h as f32 / 2.0, f.h as f32)
    };
    // Remember the last visible position in case the shot kills its target.
    let mut last = BTreeMap::<ShotKey, ShotArt>::new();
    let mut landed: BTreeMap<u32, usize> = BTreeMap::new();
    let mut beams = 0;
    for _ in 0..8 * 24 {
        step(&mut g, &mut art);
        for (key, a) in std::mem::take(&mut last) {
            if art.shots.contains_key(&key) {
                continue;
            }
            let Target::Unit(id) = key.2 else { panic!("{key:?}") };
            *landed.entry(id).or_insert(0) += 1;
            let strike = art.strike_height(a.projectile);
            let (x, y) = match art.target_pixel(&g, key.2) {
                Some((x, y)) => (x as f32 + a.scatter.0, y as f32 + a.scatter.1),
                None => (a.aim.0, a.aim.1 - strike - a.rise),
            };
            assert!(art.hits.iter().any(|h| {
                h.projectile == a.projectile && h.started == a.arrives
                    && (h.at.0 - x).abs() < 1e-3 && (h.at.1 - strike - h.rise - y).abs() < 1e-3
            }), "missing impact at {x}, {y} for {key:?}");
        }
        for (key, a) in &art.shots {
            let Target::Unit(id) = key.2 else { continue };
            let Some(l) = art.looks.get(&id) else { continue };
            let (x, y) = art.body_pixel(l);
            let (end, lift, _) = art.place(a, a.arrives);
            assert!((end.0 - a.scatter.0 - x as f32).abs() < 1e-3);
            assert!((end.1 - lift - a.scatter.1 - y as f32).abs() < 1e-3);
            let strike = art.strike_height(a.projectile);
            if art.kinds[l.kind].air {
                let (mid, h) = body(&art, id);
                assert!((lift - mid).abs() <= h / 4.0, "shot at {id} reaches {lift}, body midpoint {mid}, height {h}");
                assert!(lift >= strike + 10.0, "{lift}");
            } else {
                assert!(lift > strike, "a pellet should reach the raptor's body at {lift} px");
            }
            last.insert(*key, a.clone());
        }
        let held = |(k, b): &(&(u32, u64, Target), &BeamArt)| k.2 == Target::Unit(ptero) && art.looks.contains_key(&ptero) && art.clock() < b.launched + 7;
        for (_, b) in art.beams.iter().filter(held) {
            let ((mid, h), strike) = (body(&art, ptero), art.strike_height(b.projectile));
            assert!((strike + b.rise - mid).abs() <= h / 4.0, "a beam ends {:.1} px up; the pterosaur's middle is {mid:.1} up", strike + b.rise);
            beams += 1;
        }
    }
    for id in [ptero, beetle, raptor] {
        assert!(landed.get(&id).copied().unwrap_or(0) >= 5, "{landed:?} at {id}");
    }
    assert!(beams >= 7, "{beams} ticks of beams seen");
}

/// A unit turning into another kind whirls into it (`transform`), as far through as the sim
/// is, glowing in its side's team colour: a Siege Tank drawn as the Dinosaur sieging, drawn as
/// the Megabeast, on each side.
#[test]
fn a_transforming_unit_whirls_in_its_sides_team_colour() {
    let row = ".".repeat(30);
    let mut g = game_drawn_as(&vec![row; 12].join("\n"), &[("siege_tank", "dinosaur"), ("siege_tank_sieged", "megabeast")]);
    let tanks = [place(&mut g, 1, "siege_tank", 1, (10, 6))[0], place(&mut g, 2, "siege_tank", 1, (18, 6))[0]];
    let mut art = MatchArt::new(&g);
    // Each side's glow is its team colour and two tints of it toward white.
    let pal = art.palette();
    for (side, team) in [colors::TEAM[0].1, colors::TEAM[1].1].into_iter().enumerate() {
        let gl = transform::glow(side);
        assert_eq!(pal.rgb(gl[0]), team);
        assert!(pal.rgb(gl[1]).iter().zip(team).all(|(&t, c)| t >= c) && pal.rgb(gl[2]).iter().zip(pal.rgb(gl[1])).all(|(&t, c)| t >= c));
        assert_eq!(gl[3], palette::WHITE);
    }
    for t in tanks {
        g.cast(t, "Siege Mode", autorts_sim::combat::CastTarget::Myself).unwrap();
    }
    let sieged = g.world.kind_index("siege_tank_sieged").unwrap();
    let total = g.morph_ticks(g.world.unit(tanks[0]).unwrap().kind, sieged);
    assert!(total > 20 && total < transform::WHIRL, "{total}");
    let mut cam = Camera { x: 0, y: 0 };
    cam.center_on(14 * TILE_PX, 6 * TILE_PX, &g.world.map);
    let count = |art: &MatchArt, g: &Game, side: usize| {
        let mut fb = Framebuffer::new();
        crate::view::draw_match(&mut fb, g, cam, None, art, &[]);
        fb.px.iter().filter(|&&i| transform::glow(side)[..3].contains(&i)).count()
    };
    let mut done = Vec::new();
    for tick in 1..total {
        step(&mut g, &mut art);
        let m = art.looks[&tanks[0]].morph.as_ref().unwrap();
        assert!(matches!(&m.how, Change::Whirl(p) if !p.is_empty()));
        assert_eq!((m.into, m.total), (sieged, total));
        done.push(m.done);
        if tick == total / 2 {
            assert!(count(&art, &g, 0) > 100 && count(&art, &g, 1) > 100, "{} {}", count(&art, &g, 0), count(&art, &g, 1));
        }
    }
    assert_eq!(done, (1..total).collect::<Vec<_>>(), "a tick at a time");
    step(&mut g, &mut art);
    let l = &art.looks[&tanks[0]];
    assert!(l.morph.is_none() && l.kind == sieged);
    assert_eq!(count(&art, &g, 0) + count(&art, &g, 1), 0);
}

#[test]
fn the_megabeast_digs_in_fires_and_limbers_up_on_the_sim_clock() {
    use autorts_sim::data::{Faction, RULES_TOML, Rules};
    use autorts_sim::game::MapResources;
    use autorts_sim::map::Map;

    let f = Faction::parse(include_str!("../../../data/teams/bombard.toml")).unwrap();
    let mut g = Game::new(
        Map::parse(&vec![".".repeat(32); 24].join("\n")).unwrap(),
        MapResources { matter_per_patch: 0, energy_per_node: 0 },
        Rules::parse(RULES_TOML).unwrap(),
        vec![f],
        &[0, 0],
    );
    // Returning to the mobile form needs two supply.
    g.add_building(g.building_kind_index(0, "keep").unwrap(), 1, 2, 2, true);
    let id = place(&mut g, 1, "culverin", 1, (10, 10))[0];
    let mut art = MatchArt::new(&g);
    let mobile = g.world.kind_index("culverin").unwrap();
    let fixed = g.world.kind_index("culverin_dug_in").unwrap();
    assert!(!art.kinds[mobile].dug_in && art.kinds[fixed].dug_in);
    let s = &art.set.units[art.kinds[mobile].sprite];
    for d in 0..8 {
        for (clip, len) in [(&s.dig_in, 15), (&s.dug_in, 16), (&s.limber, 15), (&s.siege_fire, 11)] {
            assert_eq!(clip[d].len(), len);
            for frame in &clip[d] {
                assert!(art.set.casts.contains_key(&(frame.x, frame.y)));
            }
        }
    }
    for (from, into, name, clip) in [
        (mobile, fixed, "culverin_dug_in", &s.dig_in),
        (fixed, mobile, "culverin", &s.limber),
    ] {
        g.transform(id, name).unwrap();
        let total = g.morph_ticks(from, into);
        for tick in 1..total {
            step(&mut g, &mut art);
            let l = &art.looks[&id];
            let frames = &clip[l.facing];
            let i = tick as usize * frames.len() / total as usize;
            assert!(std::ptr::eq(art.frame(l), &frames[i]));
        }
        step(&mut g, &mut art);
        assert_eq!(art.looks[&id].kind, into);
        if into == mobile { break; }

        for _ in 0..4 * TICKS_PER_SECOND {
            step(&mut g, &mut art);
            let l = &art.looks[&id];
            assert!(s.dug_in[l.facing].iter().any(|f| std::ptr::eq(art.frame(l), f)));
        }
        let victim = place(&mut g, 2, "pikeman", 1, (17, 10))[0];
        g.order_hold(&[victim]);
        let hp = g.fighter(victim).unwrap().hp;
        for _ in 0..3 * TICKS_PER_SECOND {
            step(&mut g, &mut art);
            if !g.shots.is_empty() { break; }
        }
        let l = &art.looks[&id];
        let launch = s.siege_launch[l.facing];
        assert!(std::ptr::eq(art.frame(l), &s.siege_fire[l.facing][launch.frame]));
        let shot = art.shots.values().next().unwrap();
        let (ground, lift, f) = art.place(shot, art.clock());
        assert_eq!(ground, (l.pos.0 + launch.dx, l.pos.1 + launch.dy));
        assert_eq!(lift, launch.lift);
        assert!(s.siege_shot.iter().any(|p| std::ptr::eq(p, f)));
        let at = shot.arrives;
        let (_, top, _) = art.place(shot, shot.launched + (at - shot.launched) / 2);
        assert!(top > lift);
        // Check the same missile fired to the four axes and four diagonals. Even a
        // long shot due south rises off the back and one due north drops onto its target.
        for (dx, dy) in [(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)] {
            let mut arc = shot.clone();
            arc.aim = (arc.start.0 + (dx * 320) as f32, arc.start.1 + (dy * 320) as f32);
            let screen = |tick| {
                let ((x, y), lift, _) = art.place(&arc, tick);
                (x, y - lift)
            };
            assert!(screen(arc.launched + 1).1 < screen(arc.launched).1);
            assert!(screen(at - 1).1 < screen(at).1);
            assert_eq!(screen(at), (arc.aim.0, arc.aim.1 - arc.rise));
        }
        while art.clock() < at {
            assert_eq!(g.fighter(victim).unwrap().hp, hp);
            assert!(art.hits.is_empty());
            step(&mut g, &mut art);
        }
        assert!(g.fighter(victim).unwrap().hp < hp);
        assert!(art.shots.is_empty());
        let hit = &art.hits[0];
        assert_eq!(hit.started, at);
        let impact = art.projectiles[hit.projectile].impacts(s);
        assert!(std::ptr::eq(&impact[0], &s.siege_hit[0]));
        assert_eq!((hit.at.0 as i32, (hit.at.1 - hit.rise) as i32), art.body_pixel(&art.looks[&victim]));
    }
}

#[test]
fn the_two_wheeler_and_tank_share_one_reversible_ground_clip() {
    let mut art = MatchArt::new(&flat_game(20, 12));
    let set = art.set;
    let bot = art.kinds.len();
    let tank = bot + 1;
    for name in ["robot1", "robot3", "robot2_buggy"] {
        let sprite = set.units.iter().position(|s| s.name == name).unwrap();
        art.kinds.push(KindArt { sprite, air: false, dug_in: false, skins: [None; 2], table: [0, 0], ring: (8, 5) });
    }
    let how = |a, b, d| change(set, &art.kinds, &art.tables, a, b, d, 0);
    assert!(matches!(how(bot, tank + 1, 0), Change::Whirl(p) if !p.is_empty()));
    for facing in 0..8 {
        let clip = &set.units[art.kinds[bot].sprite].transform[facing];
        assert_eq!(clip.len(), 12);
        for (start, into) in [(bot, tank), (tank, bot)] {
            let mut l = Look::new(start, 1, (100.0, 100.0), None);
            l.facing = facing;
            for done in 0..36 {
                l.morph = Some(Morph { into, facing, done, total: 36, how: how(start, into, facing) });
                let k = (done / 3) as usize;
                let index = if start == bot { k } else { 11 - k };
                let frame = &clip[index];
                assert!(std::ptr::eq(art.frame(&l), frame));
                let shadow = art.shadow_pose(&l, l.pos);
                assert!(std::ptr::eq(shadow.frame, frame));
                assert_eq!(shadow.sprite.name, if index < 6 { "robot1" } else { "robot3" });
            }
        }
    }
}

/// A unit turning between its own ground and flying forms takes off, or lands, as drawn: the
/// 2x2 beetle's landing, played backwards to take off.
#[test]
fn turning_between_ground_and_flying_forms_takes_off_and_lands_as_drawn() {
    let g = flat_game(20, 12);
    let mut art = MatchArt::new(&g);
    let set = art.set;
    let beetle = set.units.iter().position(|s| s.name == "beetle2").unwrap();
    let dino = set.units.iter().position(|s| s.name == "dinosaur").unwrap();
    let n = art.kinds.len();
    for (sprite, air) in [(beetle, false), (beetle, true), (dino, false)] {
        art.kinds.push(KindArt { sprite, air, dug_in: false, skins: [None; 2], table: [0, 0], ring: (8, 5) });
    }
    let (ground, flier, other) = (n, n + 1, n + 2);
    let how = |a, b| change(set, &art.kinds, &art.tables, a, b, 1, 0);
    assert!(matches!(how(ground, flier), Change::Flight { up: true }));
    assert!(matches!(how(flier, ground), Change::Flight { up: false }));
    assert!(matches!(how(ground, other), Change::Whirl(p) if !p.is_empty()));
    let land = &set.units[beetle].land[1];
    let at = |kind, up, done| {
        let mut l = Look::new(kind, 1, (100.0, 100.0), None);
        l.facing = 1;
        l.morph = Some(Morph { into: if up { flier } else { ground }, facing: 1, done, total: 30, how: Change::Flight { up } });
        art.frame(&l) as *const Frame
    };
    assert_eq!(at(ground, true, 0), &land[land.len() - 1] as *const Frame, "it takes off from the ground");
    assert_eq!(at(ground, true, 29), &land[0] as *const Frame);
    assert_eq!(at(flier, false, 0), &land[0] as *const Frame, "it lands from the air");
    assert_eq!(at(flier, false, 29), &land[land.len() - 1] as *const Frame);
}

fn map_text(name: &str) -> &'static str {
    autorts_sim::game::MAPS.iter().find(|m| m.0 == name).unwrap().1
}

#[test]
fn matter_tracks_the_original_amount_even_for_fractional_thirds() {
    for (initial, first, second) in [(1_500_000, 1_000_000, 500_000), (1000, 666, 333), (2000, 1333, 666)] {
        assert_eq!(patch_stage(initial, initial), 0);
        assert_eq!(patch_stage(initial, first + 1), 0);
        assert_eq!(patch_stage(initial, first), 1);
        assert_eq!(patch_stage(initial, second + 1), 1);
        assert_eq!(patch_stage(initial, second), 2);
        assert_eq!(patch_stage(initial, 1), 2);
        assert_eq!(patch_stage(initial, 0), 3);
    }
    assert_eq!(patch_stage(0, 0), 3);
}

/// A match on one of the game's maps is drawn on the map's art, in the look chosen as it
/// starts: the art's own pixels under everything, a unit's shadow the ground in shade, and
/// each matter patch an outcrop on its tile, bare once it's dry.
#[test]
fn a_match_is_drawn_on_its_maps_art() {
    use crate::map_art::{Look, Theme, set_look};
    set_look(Look::All(Theme::Moon));
    let mut g = game_drawn_as(map_text("canyon"), &[("marine", "raptor")]);
    // On the first player's plateau, clear of its edge.
    let id = place(&mut g, 1, "marine", 1, (20, 6))[0];
    let art = MatchArt::new(&g);
    let ground = art.ground().expect("the canyon has art");
    assert_eq!((ground.map, ground.theme), ("canyon", Theme::Moon));
    let cam = Camera { x: 512, y: 0 };
    let mut fb = Framebuffer::new();
    crate::view::draw_match(&mut fb, &g, cam, None, &art, &[]);
    // The view's corners are the art's own pixels.
    for (sx, sy) in [(0usize, 0usize), (FB_W - 1, 0), (0, VIEW_H as usize - 1), (FB_W - 1, VIEW_H as usize - 1)] {
        assert_eq!(fb.get(sx, sy), palette::GROUND);
        assert_eq!(fb.ground[sy * FB_W + sx], ground.at(cam.x as usize + sx, cam.y as usize + sy));
    }
    // The unit's shadow: ground in shade, down and to the right of its feet, the art's colour
    // still under it.
    let (x, y) = art.looks[&id].pos;
    let (ux, uy) = (x as usize - cam.x as usize, y as usize - cam.y as usize);
    let shaded: Vec<usize> = (0..VIEW_H as usize * FB_W).filter(|&i| fb.px[i] == palette::GROUND_SHADE).collect();
    // (The start's workers, and a base spot's outline, are shade elsewhere in the view.)
    let near = |i: &&usize| (*i % FB_W).abs_diff(ux + 16) < 60 && (*i / FB_W).abs_diff(uy) < 60;
    assert!(shaded.iter().filter(near).count() > 40, "{}", shaded.iter().filter(near).count());
    assert!(shaded.iter().filter(near).any(|&i| i % FB_W > ux + 8 && i / FB_W >= uy - 4));
    assert!(shaded.iter().all(|&i| fb.ground[i] == ground.at(cam.x as usize + i % FB_W, cam.y as usize + i / FB_W)));
    // The palette shows the art's colours, and a shadow as the moon's shade of them.
    let pal = art.palette();
    let c = ground.colors()[fb.ground[0] as usize];
    assert_eq!(pal.shown(palette::GROUND, fb.ground[0]), (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32);
    assert!(pal.shown(palette::GROUND_SHADE, fb.ground[0]) != pal.shown(palette::GROUND, fb.ground[0]));
    // The canyon's first patch at (6, 16) has four stages on the same ground.
    let patch = g.nodes.iter().position(|n| n.resource == Resource::Matter).unwrap();
    let (tx, ty, ..) = g.nodes[patch].rect;
    let cam = Camera { x: (tx * TILE_PX - 400).max(0), y: (ty * TILE_PX - 200).max(0) };
    // It casts a shadow as a unit does, dry or not: the ground in shade past its right side,
    // the art's colour still under it. (No unit is near enough to cast there.)
    let (px, py) = (tx * TILE_PX, ty * TILE_PX);
    assert!(g.world.units.iter().all(|u| (u.pos.x / SUB - px).abs() > 120 || (u.pos.y / SUB - py).abs() > 120));
    let shot = |g: &Game| {
        let mut fb = Framebuffer::new();
        crate::view::draw_match(&mut fb, g, cam, None, &art, &[]);
        let (sx, sy) = ((px - cam.x) as usize, (py - cam.y) as usize);
        let cast: Vec<usize> = (sy..sy + 48).flat_map(|y| (sx + 32..sx + 64).map(move |x| y * FB_W + x)).filter(|&i| fb.px[i] == palette::GROUND_SHADE).collect();
        assert!(!cast.is_empty());
        assert!(cast.iter().all(|&i| fb.ground[i] == ground.at(cam.x as usize + i % FB_W, cam.y as usize + i / FB_W)));
        let pixels = (0..32).flat_map(|r| &fb.px[(sy + r) * FB_W + sx..(sy + r) * FB_W + sx + 32]);
        let crystal = pixels.clone().filter(|&&p| p == palette::MATTER || p == palette::MATTER_EDGE).count();
        let rock = pixels.filter(|&&p| p as usize >= FIRST_INDEX).count();
        (crystal, rock, cast.len())
    };
    g.matter_per_patch_milli = 1_500_000;
    let [full, two, one, dry] = [1_500_000, 1_000_000, 500_000, 0].map(|amount| {
        g.nodes[patch].remaining_milli = amount;
        shot(&g)
    });
    assert!(full.0 > two.0 && two.0 > one.0 && one.0 > 0);
    assert_eq!(dry.0, 0);
    assert!(dry.1 > 200);
    assert!(full.2 > 60 && full.2 > dry.2);
    // Under a player's fog, ground it has seen and can't see now is the same art, dimmer, and
    // ground it never saw dimmer still, but never black.
    let cam = Camera { x: 512, y: 0 };
    let far = place(&mut g, 1, "marine", 1, (40, 4))[0];
    g.see_now();
    g.world.units.retain(|u| u.id != far);
    g.see_now();
    let art = MatchArt::new(&g);
    let mut unfogged = Framebuffer::new();
    crate::view::draw_match(&mut unfogged, &g, cam, None, &art, &[]);
    let mut fb = Framebuffer::new();
    crate::view::draw_match(&mut fb, &g, cam, Some(1), &art, &[]);
    let (mut clear, mut remembered, mut never) = (0, 0, 0);
    let state = |x: i32, y: i32| (g.visible(1, x, y), g.explored(1, x, y));
    for ty in 0..13 {
        for tx in 16..46 {
            let i = (ty * TILE_PX - cam.y + 5) as usize * FB_W + (tx * TILE_PX - cam.x + 5) as usize;
            let ground = |p: u8| matches!(p, palette::GROUND | palette::GROUND_SHADE);
            if ground(fb.px[i]) && ground(unfogged.px[i]) {
                assert_eq!(fb.ground[i], unfogged.ground[i], "tile {tx}, {ty}");
            }
            // (At the edge of what it sees, the light is on its way from one to the other.)
            let round = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (tx + dx, (ty + dy).max(0))));
            if round.clone().any(|(x, y)| state(x, y) != state(tx, ty)) {
                continue;
            }
            let (own, shown) = (pal.shown(fb.px[i], fb.ground[i]), fb.shown(&pal, i));
            let dimmer = (0..3).all(|k| (shown >> (8 * k)) & 255 <= 255 & ((own >> (8 * k)) + 40)) && shown != own;
            match state(tx, ty) {
                (true, _) => {
                    clear += 1;
                    assert_eq!((fb.light[i], shown), (crate::present::LIT, own));
                }
                (_, true) => {
                    remembered += 1;
                    assert_eq!(fb.light[i], crate::fog::REMEMBERED);
                    assert!(dimmer, "tile {tx}, {ty}");
                }
                _ => {
                    never += 1;
                    assert_eq!(fb.light[i], crate::fog::UNSEEN);
                    assert!(dimmer && shown != 0, "tile {tx}, {ty}");
                }
            }
        }
    }
    assert!(clear > 20 && remembered > 20 && never > 20, "{clear} {remembered} {never}");
    // In the plain look the same match is on flat tiles.
    set_look(Look::Plain);
    let plain = MatchArt::new(&g);
    assert!(plain.ground().is_none());
    let mut fb = Framebuffer::new();
    crate::view::draw_match(&mut fb, &g, Camera { x: 512, y: 0 }, None, &plain, &[]);
    assert!(!fb.px.contains(&palette::GROUND) && !fb.px.contains(&palette::GROUND_SHADE));
    assert!(fb.px.contains(&palette::HIGH));
    set_look(Look::Own);
}

/// For looking at: units round the canyon's cliffs and stairs on its art, saved to the
/// folder named by `AUTORTS_PICTURES`.
#[test]
#[ignore]
fn pictures_of_units_on_the_art() {
    use crate::map_art::{Look, Theme, set_look};
    let Ok(dir) = std::env::var("AUTORTS_PICTURES") else { return };
    for theme in Theme::ALL {
        set_look(Look::All(theme));
        let mut g = game_drawn_as(map_text("canyon"), &[("marine", "raptor"), ("zergling", "beetle1"), ("guardian", "pterosaur_air"), ("hydralisk", "toad")]);
        // Along the first plateau's east and south edges, on its stairs, below its south face, and
        // on the low ground beside the lower plateau's diagonal.
        for (i, t) in [(27, 8), (29, 10), (26, 16), (29, 16), (31, 16), (33, 17), (20, 24), (24, 24), (20, 28), (26, 28), (12, 27)].into_iter().enumerate() {
            place(&mut g, 1 + (i % 2) as u8, ["marine", "zergling", "hydralisk"][i % 3], 2, t);
        }
        place(&mut g, 2, "guardian", 1, (31, 11));
        place(&mut g, 2, "guardian", 1, (22, 26));
        // (This game's nodes start empty: fill them, all but one patch in view.)
        for n in &mut g.nodes {
            n.remaining_milli = if n.rect.0 == 40 { 0 } else { 1_000_000 };
        }
        let art = MatchArt::new(&g);
        let pal = art.palette();
        for (n, cam) in [Camera { x: 500, y: 150 }, Camera { x: 250, y: 560 }].into_iter().enumerate() {
            let mut fb = Framebuffer::new();
            crate::view::draw_match(&mut fb, &g, cam, None, &art, &[]);
            let (w, h) = (2 * FB_W, 2 * crate::present::FB_H);
            let mut out = vec![0u32; w * h];
            crate::present::present(&fb, &pal, &mut out, w, h);
            let rgb: Vec<u8> = out.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]).collect();
            crate::screenshot::write_png(std::path::Path::new(&format!("{dir}/units_{}_{n}.png", theme.name())), w as u32, h as u32, &rgb).unwrap();
        }
    }
    set_look(Look::Own);
}

/// A cast plays its animation as an attack does (2026-12-20): the Firebat's Stim, its
/// special, from the cast's start, reaching the frame halfway through as Stim takes effect.
/// And a Medic plays its special over and over while it heals, standing by its patient.
#[test]
fn casts_and_healing_play_their_animations() {
    let mut g = flat_game(30, 12);
    let f = place(&mut g, 1, "firebat", 1, (5, 5))[0];
    let mut art = MatchArt::new(&g);
    step(&mut g, &mut art);
    g.cast(f, "Stim", CastTarget::Myself).unwrap();
    let c = g.fighter(f).unwrap().casting.clone().unwrap();
    let mut frames = Vec::new();
    while g.world.tick <= c.at {
        step(&mut g, &mut art);
        let a = art.looks[&f].act.unwrap_or_else(|| panic!("tick {}: not casting", g.world.tick));
        assert_eq!((a.kind, a.started, a.at), (AttackType::Special, c.started, c.at));
        frames.push(a.frame(art.clock()));
    }
    assert!(g.fighter(f).unwrap().stim.is_some());
    let s = &art.set.units[art.kinds[art.looks[&f].kind].sprite];
    assert_eq!(*frames.last().unwrap(), s.special[art.looks[&f].facing].len() / 2, "halfway as it takes effect: {frames:?}");
    assert!(frames.windows(2).all(|w| w[0] <= w[1]) && frames[0] < frames[frames.len() - 1], "{frames:?}");

    let mut g = flat_game(30, 12);
    let medic = place(&mut g, 1, "medic", 1, (5, 5))[0];
    let marine = place(&mut g, 1, "marine", 1, (6, 5))[0];
    g.fighters.get_mut(&medic).unwrap().mana = 200_000;
    g.fighters.get_mut(&marine).unwrap().hp = 5_000;
    let mut art = MatchArt::new(&g);
    let mut healing = 0;
    for _ in 0..3 * 24 {
        step(&mut g, &mut art);
        if g.fighter(medic).unwrap().healing.is_some() && !g.world.unit(medic).unwrap().is_moving() {
            let a = art.looks[&medic].act.expect("healing plays an animation");
            assert_eq!(a.kind, AttackType::Special);
            healing += 1;
        }
    }
    assert!(healing > 24, "healed for {healing} ticks");
}

/// A climber in a match shows its own jump over a cliff: its jump's pictures (or, for a beetle or
/// the flying robot, its wings'), in the air between the two sides, facing the way it goes, and
/// its walk again when it's over.
#[test]
fn a_climber_in_a_match_shows_its_jump_over_a_cliff() {
    use autorts_sim::data::{Faction, Movement, RULES_TOML, Rules};
    use autorts_sim::test_factions::TERRAN_TOML;
    use autorts_sim::game::MapResources;
    use autorts_sim::jump::Part;
    use autorts_sim::map::Map;
    let map: Vec<String> = (0..16).map(|y| match y { 0..7 => "'", 7 => "#", _ => "." }.repeat(20)).collect();
    let map = Map::parse(&map.join("\n")).unwrap();
    for sprite in ["raptor", "toad", "beetle1", "beetle2", "robot2", "robot2_buggy", "megabeast"] {
        let mut f = Faction::parse(TERRAN_TOML).unwrap();
        let marine = f.units.iter_mut().find(|u| u.id == "marine").unwrap();
        (marine.sprite, marine.movement) = (sprite.into(), vec![Movement::Walk, Movement::Climb]);
        let mut g = Game::new(map.clone(), MapResources { matter_per_patch: 0, energy_per_node: 0 }, Rules::parse(RULES_TOML).unwrap(), vec![f.clone(), f], &[0, 1]);
        let k = g.unit_kind_index(0, "marine").unwrap();
        let id = g.spawn_unit(1, k, Pos::tile_center(10, 12));
        let mut art = MatchArt::new(&g);
        art.update(&g);
        let s = art.set.units.iter().find(|u| u.name == sprite).unwrap();
        g.order_move_units(&[id], Pos::tile_center(10, 3));
        let (mut aloft, mut after, mut last) = (0, 0, f32::MAX);
        for _ in 0..24 * 12 {
            g.step();
            art.update(&g);
            let (u, l) = (g.world.unit(id).unwrap(), &art.looks[&id]);
            let shown = art.frame(l);
            let in_strip = |strip: &[Frame]| strip.iter().any(|f| std::ptr::eq(f, shown));
            let Some(j) = &u.jump else {
                assert!(l.jump.is_none());
                after += (aloft > 0) as u32;
                assert_eq!(l.pos, px(u.pos), "{sprite}: it's drawn where it stands");
                assert!(aloft == 0 || in_strip(&s.walk[l.facing]) || std::ptr::eq(shown, &s.stand[l.facing]), "{sprite}: it walks on");
                continue;
            };
            assert_eq!(l.facing, 4, "{sprite}: it faces up the cliff");
            match j.part().0 {
                Part::Air => {
                    aloft += 1;
                    let fits = if !s.jump[4].is_empty() { in_strip(&s.jump[4]) } else if s.flies() { in_strip(&s.land[4]) || in_strip(&s.fly[4]) } else { std::ptr::eq(shown, &s.stand[4]) };
                    assert!(fits, "{sprite}: its jump's picture");
                    // Never lower than where it took off.
                    assert!(l.pos.1 <= j.take.y as f32 / SUB as f32 + 0.5, "{sprite}");
                }
                Part::Out => {
                    assert!(l.pos.1 <= last + 0.5, "{sprite}: it goes on, not back");
                    last = l.pos.1;
                }
                _ => {}
            }
        }
        assert!(aloft > 5 && after > 5, "{sprite}: {aloft} ticks in the air, {after} after");
    }
}
