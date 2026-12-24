use std::collections::BTreeSet;

use autorts_sim::cards::{self, Deck};
use autorts_sim::data::{Ability, BuffOn, Faction, Mana, Raises, Unit};
use autorts_sim::game::Game;

use crate::matches::Setup;
use crate::planner::{Composer, Means};

/// A match about to begin between two drafted decks, the first of them changed, and the ids of
/// what the change was about.
fn with(seed: u64, change: impl Fn(&mut Faction) -> Vec<String>) -> (Game, Vec<usize>) {
    let deck = |i: u64| cards::faction(&Deck::drafted_on(((seed + i) % cards::setups().len() as u64) as usize, seed * 2 + i)).unwrap();
    let mut mine = deck(0);
    let about = change(&mut mine);
    let mut s = Setup::new([0, 0], ["v5", "v5"], seed, 5);
    s.custom = [Some(mine.to_toml()), Some(deck(1).to_toml())];
    let g = s.start().unwrap().0;
    let f = g.player(1).faction;
    let kinds = about.iter().map(|id| (0..g.units.len()).find(|&u| g.units[u].faction == f && g.world.kinds[u].id == *id).unwrap()).collect();
    (g, kinds)
}

/// The units of a deck that are trained and fight.
fn fighters(f: &Faction) -> Vec<usize> {
    let trained: BTreeSet<&String> = f.buildings.iter().flat_map(|b| &b.trains).collect();
    (0..f.units.len()).filter(|&i| !f.units[i].attacks.is_empty() && trained.contains(&f.units[i].id) && !f.units[i].abilities.iter().any(|a| matches!(a, Ability::Gather { .. }))).collect()
}

fn give(u: &mut Unit, a: Ability) {
    u.mana.get_or_insert(Mana { start: 50.0, max: 100.0, regen: 1.0 });
    u.abilities.push(a);
}

/// The army chosen after so many trials with everything put up, as shares of its worth, against
/// an army of all that the other deck fights with; or, with nothing `seen`, against the stand-in.
fn chosen(g: &Game, trials: u64, seen: bool) -> (Composer, Vec<(usize, f64)>) {
    crate::fight::try_fights_at(5);
    let mut c = Composer::with(g, 1, true);
    c.even = true;
    c.mixed = true;
    c.asks_ahead = true;
    c.try_mixes(g);
    c.enemy_worth = 2000;
    c.means = Means { later: 1_000_000, trials: 2, ..Means::default() };
    let theirs = g.player(2).faction;
    let mix: Vec<(usize, i64)> = if seen { (0..g.units.len()).filter(|&u| g.units[u].faction == theirs && crate::intel::fights(g, u) && g.units[u].gather.is_empty()).map(|u| (u, 500)).collect() } else { Vec::new() };
    let all: BTreeSet<usize> = (0..g.building_kinds.len()).collect();
    let mut army = Vec::new();
    while c.search.as_ref().unwrap().looks < trials {
        if let Some(a) = c.compose(g, &mix, &all, &all) {
            army = a.army;
        }
    }
    let worth = |a: &(usize, u32)| a.1 as f64 / g.units[a.0].supply2.max(1) as f64 * super::worth(g, a.0) as f64;
    let sum: f64 = army.iter().map(worth).sum();
    (c, army.iter().map(|a| (a.0, worth(a) / sum)).collect())
}

fn share(army: &[(usize, f64)], k: usize) -> f64 {
    army.iter().find(|a| a.0 == k).map_or(0.0, |a| a.1)
}

/// The same for several pairs of decks at once: how much of each army is each of the units its
/// change was about.
fn shares(trials: u64, seen: bool, change: impl Fn(&mut Faction, usize) -> Vec<String> + Sync) -> Vec<Vec<f64>> {
    std::thread::scope(|scope| {
        let change = &change;
        let all: Vec<_> = (0..SEEDS)
            .map(|i| {
                scope.spawn(move || {
                    let (g, about) = with(40 + i as u64, |f| change(f, i));
                    let army = chosen(&g, trials, seen).1;
                    about.iter().map(|&k| share(&army, k)).collect()
                })
            })
            .collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

const SEEDS: usize = 8;

/// A unit that does three times the damage its price is for is most of the army, before
/// anything's been seen of the enemy and after.
#[test]
fn it_goes_in_on_a_unit_three_times_too_strong() {
    for seen in [false, true] {
        let found = shares(60, seen, |f, i| {
            let can = fighters(f);
            let u = &mut f.units[can[i % can.len()]];
            u.attacks.iter_mut().for_each(|a| a.damage *= 3.0);
            u.health *= 3.0;
            vec![u.id.clone()]
        });
        let mean = found.iter().map(|s| s[0]).sum::<f64>() / SEEDS as f64;
        assert!(mean > 0.75, "it's {mean:.2} of the army: {found:?}");
    }
}

/// A healer that can't attack goes with an army when it mends far more than its price is for,
/// and one that mends next to nothing stays out of it.
#[test]
fn it_takes_a_healer_for_what_it_does() {
    let healer = |by: f64| {
        shares(90, true, move |f, i| {
            let can = fighters(f);
            let u = &mut f.units[can[i % can.len()]];
            u.attacks.clear();
            u.abilities.clear();
            give(u, Ability::Heal { name: "Mends".into(), health_per_mana: 10.0 * by, amount: 20.0 * by, cooldown: 0.5, range: 3.0, research: None });
            vec![u.id.clone()]
        })
    };
    let (strong, weak) = (healer(2.0), healer(0.02));
    let with = |s: &[Vec<f64>]| s.iter().filter(|s| s[0] > 0.1).count();
    assert!(with(&strong) * 3 >= SEEDS * 2, "{strong:?}");
    assert!(with(&weak) * 4 <= SEEDS, "{weak:?}");
    // (Never an army of nothing else.)
    assert!(strong.iter().chain(&weak).all(|s| s[0] < 0.7), "{strong:?} {weak:?}");
}

/// Two units that are worth nothing much apart and are strong together are found: one that has
/// those about it do several times the damage and can't attack, and one that attacks.
#[test]
fn it_finds_a_pair() {
    let found = shares(80, true, |f, i| {
        let can = fighters(f);
        let (a, b) = (can[i % can.len()], can[(i + 1) % can.len()]);
        let aura = Ability::Buff { name: "Leads".into(), on: BuffOn::Aura, raises: Raises { damage_percent: 400.0, ..Raises::default() }, mana_cost: 0.0, range: 0.0, radius: 6.0, duration: 0.0, cooldown: 0.0, research: None };
        f.units[a].attacks.clear();
        f.units[a].abilities.clear();
        give(&mut f.units[a], aura);
        // (The rest of the deck does little damage for it to raise.)
        for &k in can.iter().filter(|&&k| k != b) {
            f.units[k].attacks.iter_mut().for_each(|a| a.damage *= 0.5);
        }
        vec![f.units[a].id.clone(), f.units[b].id.clone()]
    });
    let both = found.iter().filter(|s| s[0] > 0.05 && s[1] > 0.2).count();
    assert!(both * 2 >= SEEDS, "{found:?}");
}

/// With no army and nothing but a healer that can be made, it makes nothing.
#[test]
fn it_makes_no_healer_for_no_army() {
    let (g, about) = with(41, |f| {
        let can = fighters(f);
        let u = &mut f.units[can[0]];
        u.attacks.clear();
        u.abilities.clear();
        give(u, Ability::Heal { name: "Mends".into(), health_per_mana: 20.0, amount: 40.0, cooldown: 0.5, range: 3.0, research: None });
        vec![u.id.clone()]
    });
    let (mut c, _) = chosen(&g, 30, true);
    c.among = Some(about.into_iter().collect());
    let all: BTreeSet<usize> = (0..g.building_kinds.len()).collect();
    for _ in 0..10 {
        assert_eq!(c.compose(&g, &[], &all, &all), None);
    }
}

/// Nothing's put up for a unit that's better by no more than chance might make it, nor is one
/// that's far better passed over for want of its building; and one whose building's on its way
/// has only to be better.
#[test]
fn a_building_goes_up_only_for_what_is_clearly_better() {
    let (g, _) = with(41, |_| Vec::new());
    let kinds: Vec<usize> = (0..g.units.len()).filter(|&u| g.units[u].faction == g.player(1).faction && crate::intel::fights(&g, u) && g.units[u].gather.is_empty()).take(2).collect();
    let chosen = |worth: f64, missing: Vec<usize>| {
        let mut s = super::Search::new(&g, 1, kinds.clone());
        for _ in 0..30 {
            for (mix, worth) in [([1.0, 0.0], 0.1), ([0.0, 1.0], worth)] {
                s.tried.push(super::Tried { mix: super::Shares::new(&mix, &s.fights), foe: 0, size: 0, step: 0, worth, off: super::CHANCE });
            }
        }
        let w = super::Wanted {
            enemy: vec![(kinds[0], 1.0)],
            size: 1000.0,
            can: vec![true; 2],
            others: None,
            ready: vec![true, false],
            coming: vec![true, missing.is_empty()],
            missing: vec![Vec::new(), missing],
            prices: vec![0.0; g.building_kinds.len()],
            to_spend: 1e6,
            made_at: vec![(0, 1.0); 2],
            slots: Vec::new(),
            places: Vec::new(),
            up: Vec::new(),
            soon: 1.0,
            a_tick: 1.0,
            by_supply: 0.0,
            their_supply: 1.0,
        };
        let guess = super::Guess::new(&s.tried, &s.fights, |_| 1.0, |_, _| 1.0);
        s.settle(&guess, &w, &w.can, false, None).unwrap()[1]
    };
    assert_eq!(chosen(0.2, vec![0]), 0.0, "a little better, and it needs a building");
    assert_eq!(chosen(0.6, vec![0]), 1.0, "far better");
    assert_eq!(chosen(0.2, Vec::new()), 1.0, "a little better, and it needs none");
}

/// However much better what waits on a building would be, some of the plan is always what can be
/// made now. Zerg against nothing but Zerglings would have Mutalisks alone, and hasn't what
/// they need.
#[test]
fn the_plan_never_waits_for_a_better_army_alone() {
    crate::fight::try_fights_at(5);
    let g = Game::on_demo_map(&[1, 1]);
    let unit = |id: &str| g.world.kind_index(id).unwrap();
    let up: BTreeSet<usize> = ["hatchery", "spawning_pool"].map(|b| g.building_kind_index(1, b).unwrap()).into();
    let mut c = Composer::with(&g, 1, true);
    (c.mixed, c.asks_ahead, c.enemy_worth) = (true, true, 2000);
    c.try_mixes(&g);
    c.means = Means { later: 1_000_000, trials: 2, ..Means::default() };
    let mut army = Vec::new();
    while c.search.as_ref().unwrap().looks < 150 {
        if let Some(a) = c.compose(&g, &[(unit("zergling"), 2000)], &up, &up) {
            army = a.army;
        }
    }
    let worth = |a: &(usize, u32)| a.1 as f64 / g.units[a.0].supply2.max(1) as f64 * super::worth(&g, a.0) as f64;
    let ready = |a: &(usize, u32)| g.units[a.0].requires.iter().all(|r| up.contains(r));
    let now = army.iter().filter(|a| ready(a)).map(worth).sum::<f64>() / army.iter().map(worth).sum::<f64>();
    assert!((0.25..0.6).contains(&now), "{now:.2} of it can be made now: {army:?}");
}
