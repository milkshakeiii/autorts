//! Check the event boundary separately from the renderer. Identical orders
//! must give identical combat results in a game with or without a viewer.

use super::*;
use crate::combat::{CastTarget, Target};
use crate::fights::{flat_game, place};

#[test]
fn only_a_successful_cast_is_seen_and_history_expires() {
    let mut g = flat_game(20, 12);
    let caster = place(&mut g, 1, "firebat", 1, (5, 5))[0];
    assert!(!g.combat_events.watching());
    g.combat_events.watch();
    g.fighters.get_mut(&caster).unwrap().hp = 10_000;
    assert!(g.cast(caster, "Stim", CastTarget::Myself).is_err());
    assert_eq!(g.combat_events.recent().count(), 0);
    g.fighters.get_mut(&caster).unwrap().hp = 50_000;
    g.cast(caster, "Stim", CastTarget::Myself).unwrap();
    // It's seen when it takes effect, at its animation's frame (design/cards.md, M7).
    let at = g.fighters[&caster].casting.as_ref().map_or(g.world.tick, |c| c.at);
    g.combat_events.watch();
    while g.fighters[&caster].stim.is_none() {
        g.step();
    }
    assert!(matches!(g.combat_events.recent().next(), Some((t, CombatEvent::Cast { target: CastTarget::Myself, .. })) if *t == at));
    for _ in 0..TICKS_PER_SECOND {
        g.step();
    }
    assert_eq!(g.combat_events.recent().count(), 0);
    assert!(g.fighters[&caster].stim.is_some());
}

#[test]
fn healing_is_a_transfer_not_a_chase() {
    let mut g = flat_game(30, 12);
    let patient = place(&mut g, 1, "marine", 1, (5, 5))[0];
    let medic = place(&mut g, 1, "medic", 1, (9, 5))[0];
    g.fighters.get_mut(&patient).unwrap().hp = 10_000;
    g.combat_events.watch();
    for _ in 0..72 {
        let before = g.fighters[&patient].hp;
        g.step();
        if g.fighters[&patient].hp > before {
            let (tick, event) = g.combat_events.recent().next().unwrap();
            assert_eq!(*tick + 1, g.world.tick);
            assert!(matches!(event, CombatEvent::Cast { caster, target: CastTarget::Unit(id), .. }
                if *caster == medic && *id == patient));
            return;
        }
        assert_eq!(g.combat_events.recent().count(), 0);
    }
    panic!("medic did not reach the patient");
}

#[test]
fn splash_records_only_the_actual_victims_and_does_not_change_combat() {
    let run = |watch: bool| {
        let mut g = flat_game(30, 16);
        let tank = place(&mut g, 1, "siege_tank_sieged", 1, (4, 5))[0];
        let victims = place(&mut g, 2, "zergling", 2, (11, 5));
        let far = place(&mut g, 2, "zergling", 1, (20, 9))[0];
        g.order_hold(&victims);
        g.order_hold(&[far]);
        g.order_attack(&[tank], Target::Unit(victims[0]));
        if watch {
            g.combat_events.watch();
        }
        let mut saw = false;
        let mut arrival = None;
        for _ in 0..48 {
            g.step();
            if let Some(shot) = g.shots.first() {
                arrival = Some(shot.arrives);
            }
            if let Some((tick, CombatEvent::Strike { hits, area, .. })) = g.combat_events.recent().next() {
                if !saw {
                    assert_eq!(*tick + 1, g.world.tick);
                }
                assert_eq!(Some(*tick), arrival);
                assert!(matches!(area, Some((AreaShape::Splash, _, _))));
                assert_eq!(
                    hits.iter().map(|h| h.0).collect::<Vec<_>>(),
                    victims.iter().map(|&id| Target::Unit(id)).collect::<Vec<_>>()
                );
                saw = true;
            }
        }
        assert_eq!(saw, watch);
        assert_eq!(g.combat_events.watching(), watch);
        g.fighters.iter().map(|(&id, f)| (id, f.hp, f.mana, f.cooldowns.clone())).collect::<Vec<_>>()
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn first_poison_pulse_waits_for_the_projectile() {
    let mut g = flat_game(30, 12);
    let shooter = place(&mut g, 2, "hydralisk", 1, (4, 5))[0];
    let target = place(&mut g, 1, "marine", 1, (8, 5))[0];
    g.order_hold(&[target]);
    g.fighters.get_mut(&target).unwrap().cooldowns.fill(999);
    g.order_attack(&[shooter], Target::Unit(target));
    g.combat_events.watch();
    let mut launched = false;
    for _ in 0..48 {
        g.step();
        launched |= !g.shots.is_empty();
        if !g.fighters[&target].poisons.is_empty() {
            assert!(launched);
            let (tick, e) = g.combat_events.recent().next().unwrap();
            assert_eq!(*tick + 1, g.world.tick);
            assert!(matches!(e, CombatEvent::Strike { travelled: true, effects, .. }
                if matches!(effects.as_slice(), [EffectRules::Poison { .. }])));
            return;
        }
        assert_eq!(g.combat_events.recent().count(), 0);
    }
    panic!("the projectile never landed");
}
