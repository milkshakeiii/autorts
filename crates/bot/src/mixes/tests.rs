//! The chooser finds out what's strong, whatever makes it so, and nothing here tells it.

use std::collections::BTreeSet;

use autorts_sim::cards::{self, Deck};
use autorts_sim::data::{Ability, Faction, TERRAN_TOML, Targets, Unit, ZERG_TOML};
use autorts_sim::game::Game;

use crate::fight::try_fights_at;
use crate::matches::Setup;
use crate::planner::{Composer, Wanted, worth};

fn kind(g: &Game, player: u8, id: &str) -> usize {
    g.unit_kind_index(g.player(player).faction, id).unwrap()
}

/// What's chosen against an army with every building up, by worth, after so many fights.
fn chosen(g: &Game, me: u8, seen: &[(usize, i64)], fights: usize) -> Vec<(usize, f64)> {
    chosen_without(g, me, seen, fights, None)
}

fn chosen_without(g: &Game, me: u8, seen: &[(usize, i64)], fights: usize, without: Option<usize>) -> Vec<(usize, f64)> {
    try_fights_at(5);
    let up: BTreeSet<usize> = (0..g.building_kinds.len()).collect();
    let mut composer = Composer::by_mixes(g, me);
    composer.among = without.map(|w| (0..g.units.len()).filter(|&k| k != w).collect());
    let wanted = Wanted { seen: seen.to_vec(), foe_worth: 2400.0, ..Default::default() };
    let mut army = Vec::new();
    for _ in 0..1000 {
        if let Some(c) = composer.compose_mixes(g, &wanted, &up) {
            army = c.army;
        }
        let m = composer.mixes.as_ref().unwrap();
        if m.fought >= fights || m.rests() {
            break;
        }
    }
    let by: Vec<(usize, f64)> = army.iter().map(|&(k, s)| (k, s as f64 * worth(g, k) as f64 / g.units[k].supply2.max(1) as f64)).collect();
    let sum: f64 = by.iter().map(|b| b.1).sum();
    by.into_iter().map(|(k, w)| (k, w / sum)).collect()
}

/// The demo's two factions with units changed, by their ids.
fn changed(change: impl Fn(&str, &mut Unit)) -> Game {
    let mut m = Setup::new([0, 1], ["idle", "idle"], 1, 30);
    for (side, toml) in [TERRAN_TOML, ZERG_TOML].iter().enumerate() {
        let mut f = Faction::parse(toml).unwrap();
        for u in &mut f.units {
            let id = u.id.clone();
            change(&id, u);
        }
        m.custom[side] = Some(f.to_toml());
    }
    m.start().unwrap().0
}

fn share(army: &[(usize, f64)], kind: usize) -> f64 {
    army.iter().filter(|a| a.0 == kind).map(|a| a.1).sum()
}

fn said(g: &Game, army: &[(usize, f64)]) -> String {
    army.iter().map(|&(k, s)| format!("{} {:.0}%", g.world.kinds[k].id, 100.0 * s)).collect::<Vec<_>>().join(", ")
}

/// A healer that mends ten times what it should for its mana and its time is worth having many
/// of, though it can't hurt a fly; as it is, it's a small part of an army or none.
#[test]
fn an_overpowered_healer_is_found_out() {
    let medics = |g: &Game| {
        let medic = kind(g, 1, "medic");
        assert!(g.combat_kinds[medic].attacks.is_empty());
        let army = chosen(g, 1, &[(kind(g, 2, "zergling"), 1200), (kind(g, 2, "hydralisk"), 1200)], 60);
        (share(&army, medic), said(g, &army))
    };
    let before = medics(&changed(|_, _| {}));
    let g = changed(|id, u| {
        for a in &mut u.abilities {
            if let (true, Ability::Heal { amount, health_per_mana, .. }) = (id == "medic", a) {
                *amount *= 10.0;
                *health_per_mana *= 10.0;
            }
        }
    });
    let after = medics(&g);
    assert!(after.0 >= 0.15 && after.0 > before.0 + 0.1, "before {}; after {}", before.1, after.1);
    assert!(after.0 <= 0.8, "somebody has to fight: {}", after.1);
}

/// Two units that are each next to nothing alone and far too strong together: one that can take
/// a great deal and hardly hurts, and one that hurts a great deal from a distance and falls at a
/// touch.
#[test]
fn two_units_only_strong_together_are_found_out() {
    let g = changed(|id, u| match id {
        "firebat" => {
            u.health *= 6.0;
            u.attacks.iter_mut().for_each(|a| a.damage /= 20.0);
        }
        "ghost" => {
            u.health = 1.0;
            for a in &mut u.attacks {
                a.damage *= 5.0;
                a.range = 6.0;
            }
        }
        _ => {}
    });
    let (wall, gun) = (kind(&g, 1, "firebat"), kind(&g, 1, "ghost"));
    // (Leaving out one that's as good as the two of them with nearly anything.)
    let army = chosen_without(&g, 1, &[(kind(&g, 2, "zergling"), 1200), (kind(&g, 2, "hydralisk"), 1200)], 90, Some(kind(&g, 1, "vulture")));
    assert!(share(&army, wall) >= 0.1 && share(&army, gun) >= 0.2, "{}", said(&g, &army));
}

/// One unit three times too strong is most of the army or all of it, on decks as they're drafted. (The
/// best of its ground units by the numbers: a poor one made three times as strong may still not
/// be a match for a good one.)
#[test]
fn a_unit_three_times_too_strong_is_nearly_all_there_is() {
    for seed in [41, 42, 43] {
        let mut decks = [0, 1].map(|side| cards::faction(&Deck::drafted_on(side, seed)).unwrap());
        let begun = |decks: &[Faction; 2]| {
            let mut m = Setup::new([0, 0], ["idle", "idle"], seed, 30);
            for side in 0..2 {
                m.custom[side] = Some(decks[side].to_toml());
            }
            m.start().unwrap().0
        };
        let g = begun(&decks);
        let ground = |side: u8| -> Vec<String> {
            let fits = |&k: &usize| g.units[k].faction == g.player(side).faction && g.units[k].gather.is_empty() && !g.combat_kinds[k].attacks.is_empty() && !g.combat_kinds[k].flies && crate::planner::made_from(&g, k).is_none();
            // (Half of the enemy's can shoot up, so that a flyer isn't out of anybody's reach.)
            let up = |k: &usize| g.combat_kinds[*k].attacks.iter().any(|a| a.targets != Targets::Ground);
            let mut all: Vec<usize> = (0..g.units.len()).filter(fits).collect();
            let power = |k: usize| crate::intel::kind_power(&g, k) as f64 / (worth(&g, k) as f64 * worth(&g, k) as f64);
            if side == 1 {
                all.sort_by(|a, b| power(*b).total_cmp(&power(*a)));
            } else {
                all.sort_by_key(|k| !up(k));
            }
            all.into_iter().take(3).map(|k| g.world.kinds[k].id.clone()).collect()
        };
        let (strong, enemy) = (&ground(1)[0], ground(2));
        let u = decks[0].units.iter_mut().find(|u| u.id == *strong).unwrap();
        u.health *= 3.0;
        u.attacks.iter_mut().for_each(|a| a.damage *= 3.0);
        let g = begun(&decks);
        let strong = kind(&g, 1, strong);
        let enemy: Vec<(usize, i64)> = enemy.iter().map(|id| (kind(&g, 2, id), 800)).collect();
        let army = chosen(&g, 1, &enemy, 40);
        assert!(share(&army, strong) >= 0.5, "seed {seed}: {} of {}", said(&g, &army), g.world.kinds[strong].id);
    }
}

/// Each side of a match chooses the same army against the same army, whichever end it's at.
#[test]
fn both_sides_choose_alike() {
    for f in [0, 1] {
        let g = Game::on_demo_map(&[f, f]);
        let enemy: Vec<(usize, i64)> = (if f == 0 { ["marine", "firebat"] } else { ["zergling", "hydralisk"] }).iter().map(|id| (kind(&g, 2, id), 1200)).collect();
        assert_eq!(chosen(&g, 1, &enemy, 25), chosen(&g, 2, &enemy, 25));
    }
}

/// And a deck chooses the same army against another whichever of the two is player 1's.
#[test]
fn it_makes_no_odds_whose_deck_comes_first() {
    let decks = [0, 1].map(|side| cards::faction(&Deck::drafted_on(side, 44)).unwrap().to_toml());
    let told = [0usize, 1].map(|turned| {
        let mut m = Setup::new([0, 0], ["idle", "idle"], 44, 30);
        for side in 0..2 {
            m.custom[side] = Some(decks[side ^ turned].clone());
        }
        let g = m.start().unwrap().0;
        let (me, they) = (1 + turned as u8, 2 - turned as u8);
        let theirs: Vec<usize> = (0..g.units.len()).filter(|&k| g.units[k].faction == g.player(they).faction && g.units[k].gather.is_empty()).take(4).collect();
        let seen: Vec<(usize, i64)> = theirs.iter().map(|&k| (k, 400)).collect();
        chosen(&g, me, &seen, 30).iter().map(|&(k, s)| (g.world.kinds[k].id.clone(), s)).collect::<Vec<_>>()
    });
    assert_eq!(told[0], told[1]);
}

/// A whole match comes out the same however many helper threads there are to try its fights on.
#[test]
fn helper_threads_change_no_choice() {
    let play = |helpers: usize| {
        crate::fight::use_helpers(helpers);
        let (mut g, mut bots) = Setup::new([0, 1], ["v5x", "v5x"], 3, 30).start().unwrap();
        for _ in 0..4 * 60 * autorts_sim::world::TICKS_PER_SECOND {
            crate::matches::step(&mut g, &mut bots);
        }
        crate::fight::use_helpers(0);
        g.world.units.iter().map(|u| (u.id, u.kind, u.pos.x, u.pos.y)).collect::<Vec<_>>()
    };
    assert_eq!(play(0), play(4));
}

/// The numbers agree with what they're the arithmetic of: with every kind and some pairs tried,
/// the table says of a mix it's been told of nearly what it was told.
#[test]
fn the_table_says_what_it_was_told() {
    use super::{Fit, Tried};
    let foe = vec![(0, 1.0)];
    let own = [1.2, 0.8, 0.1];
    let real = |x: &[f64]| own.iter().zip(x).map(|(a, b)| a * b).sum::<f64>() + 2.0 * x[0] * x[2];
    let mixes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.5, 0.5, 0.0], [0.5, 0.0, 0.5], [0.0, 0.5, 0.5], [0.8, 0.0, 0.2], [0.6, 0.1, 0.3], [0.6, 0.0, 0.4]];
    let tried: Vec<Tried> = mixes.iter().map(|x| Tried { mix: x.to_vec(), foe: foe.clone(), size: 1.0, strength: real(x) }).collect();
    let fit = Fit::new(&[true; 3], &tried, &foe, 1.0);
    for x in &mixes {
        assert!((fit.table.strength(x) - real(x)).abs() < 0.12, "{x:?}: {} for {}", fit.table.strength(x), real(x));
    }
    // It's surer of what's been tried than of what hasn't, and of either less when the enemy's
    // army is another.
    assert!(fit.unsure(&[0.5, 0.0, 0.5]) < 0.1);
    let other = Fit::new(&[true; 3], &tried, &vec![(1, 1.0)], 1.0);
    assert!(other.unsure(&[0.5, 0.0, 0.5]) > 2.0 * fit.unsure(&[0.5, 0.0, 0.5]));
}
