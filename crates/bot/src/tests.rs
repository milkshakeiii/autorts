use crate::duel::{Switches, duel};
use crate::matches::Setup;

fn setup(line: &str) -> Setup {
    Setup::from_line(line).unwrap()
}

#[test]
fn a_setup_survives_being_written_as_a_line() {
    let s = Setup { factions: [1, 0], bots: ["ref0".into(), "v0".into()], seed: 77, max_minutes: 12 };
    assert_eq!(s.to_line(), "factions=zerg,terran bots=ref0,v0 seed=77 minutes=12");
    assert_eq!(Setup::from_line(&s.to_line()), Ok(s));
    assert!(Setup::from_line("factions=terran").is_err());
    assert!(Setup::from_line("bots=v0,nobody").unwrap().start().is_err());
}

/// The same setup plays out the same way every time: that's what makes a setup a
/// replay. A different seed gives a different match.
#[test]
fn a_setup_replays_exactly() {
    let s = setup("factions=zerg,terran bots=v0,ref0 seed=5 minutes=4");
    let first = s.play().unwrap();
    assert_eq!(first, s.play().unwrap());
    let other = setup("factions=zerg,terran bots=v0,ref0 seed=6 minutes=4").play().unwrap();
    assert_ne!(first.hash, other.hash);
}

/// Bot v0 beats reference bot 0 as either faction, from either start. (`tools
/// match` plays hundreds of these; this is one of each, to catch a bot that's
/// been broken outright.)
#[test]
fn v0_beats_the_reference_bot() {
    let as_terran = setup("factions=terran,zerg bots=v0,ref0 seed=1 minutes=30").play().unwrap();
    assert_eq!(as_terran.winner, Some(1), "{as_terran:?}");
    let as_zerg = setup("factions=terran,zerg bots=ref0,v0 seed=1 minutes=30").play().unwrap();
    assert_eq!(as_zerg.winner, Some(2), "{as_zerg:?}");
}

/// In an even fight, the side the tactical layer runs wins, whichever it is.
#[test]
fn tactics_win_even_fights() {
    for units in [&[("marine", 12)][..], &[("hydralisk", 12)]] {
        for player in [1u8, 2] {
            let wins = (0..6).filter(|&trial| duel(units, units, player, trial, Switches::default()).winner == Some(player)).count();
            assert!(wins >= 5, "{units:?}: player {player} with tactics won {wins} of 6");
        }
    }
}

/// Fast ranged units beat slower melee ones only by keeping away from them.
#[test]
fn kiting_wins_a_fight_reflexes_lose() {
    let (vultures, zerglings) = (&[("vulture", 6)][..], &[("zergling", 20)][..]);
    assert_eq!(duel(vultures, zerglings, 0, 1, Switches::default()).winner, Some(2));
    assert_eq!(duel(vultures, zerglings, 1, 1, Switches::default()).winner, Some(1));
    assert_eq!(duel(vultures, zerglings, 1, 1, Switches { kite: false, ..Switches::default() }).winner, Some(2));
}

/// The reaction to invisibility waits for something to react to: a unit that
/// would need research to hide doesn't count until one is seen to vanish, and a
/// unit that can hide whenever it likes counts on sight.
#[test]
fn invisibility_is_noticed_when_it_is_seen() {
    use crate::intel::Intel;
    use autorts_sim::combat::CastTarget;
    use autorts_sim::fights::{flat_game, place};

    let mut g = flat_game(30, 12);
    let m = place(&mut g, 1, "marine", 1, (5, 5));
    let z = place(&mut g, 2, "zergling", 1, (9, 5));
    g.order_hold(&m);
    g.order_hold(&z);
    g.step();
    let mut intel = Intel::new(&g, 1);
    intel.update(&g);
    assert_eq!(intel.seen.len(), 1);
    assert!(!intel.seen_invisible, "a Zergling that hasn't hidden is no warning");
    g.players[1].research.insert("burrow".into(), 1);
    g.cast(z[0], "Burrow", CastTarget::Myself).unwrap();
    g.step();
    intel.update(&g);
    assert!(intel.seen.is_empty());
    assert!(intel.seen_invisible, "it vanished in plain view");

    let mut g = flat_game(30, 12);
    let m = place(&mut g, 1, "marine", 1, (5, 5));
    let w = place(&mut g, 2, "wraith", 1, (9, 5));
    g.order_hold(&m);
    g.order_hold(&w);
    g.step();
    let mut intel = Intel::new(&g, 1);
    intel.update(&g);
    assert!(intel.seen_invisible, "a Wraith can cloak whenever it likes");
}
