//! Even fights on a flat field, to see what the tactical layer's small decisions
//! are worth: it runs one side, and the units' own reflexes run the other.

use autorts_sim::fights::{FieldLike, field_like, flat_game, place_kind};
use autorts_sim::game::Game;
use autorts_sim::rng::Rng;
use autorts_sim::terrain::Pos;
use autorts_sim::world::TICKS_PER_SECOND;

use crate::intel::Intel;
use crate::tactics::Tactics;

/// One side of a duel: unit ids and how many of each.
pub type Side<'a> = &'a [(&'a str, u32)];

/// Which of the tactical layer's small decisions are on.
#[derive(Clone, Copy, Debug)]
pub struct Switches {
    pub pull_back: bool,
    pub focus: bool,
    pub kite: bool,
    /// Puts player 1 on the east, to tell an advantage by player from one by place.
    pub swap_sides: bool,
    /// The tactical layer's level (bot v3's is 3); 0, the first, unless set.
    pub level: u8,
    /// Neither player gets a better deal than the other would (bot v4's are:
    /// see `Duel::run`).
    pub even: bool,
}

impl Default for Switches {
    fn default() -> Switches {
        Switches { pull_back: true, focus: true, kite: true, swap_sides: false, level: 0, even: false }
    }
}

/// How a duel ended: the units each player has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuelResult {
    pub left: [usize; 2],
    /// The health each side has left, in thousandths of what it started with.
    pub health: [u32; 2],
    /// The player with fighting units left when the other has none.
    pub winner: Option<u8>,
}

fn fighting(g: &Game, p: u8) -> bool {
    g.world.units.iter().any(|u| u.owner == p && crate::intel::kind_power(g, u.kind) > 0)
}

/// One fight: player 1's units (`first`) against player 2's (`second`), each
/// ordered to attack toward the other. `tactics` is the player the tactical layer
/// runs: 1, 2, or 0 for neither. Each `trial` starts from slightly different places.
pub fn duel(first: Side, second: Side, tactics: u8, trial: u64, sw: Switches) -> DuelResult {
    let base = flat_game(2, 2);
    let kinds = |side: Side| -> Vec<(usize, u32)> {
        side.iter().map(|(id, n)| (base.world.kind_index(id).unwrap_or_else(|| panic!("no unit kind {id}")), *n)).collect()
    };
    duel_kinds(&base, &kinds(first), &kinds(second), tactics, trial, sw)
}

/// The same, for unit kinds by number, with the factions and rules of `base`: any
/// game, so the bot can try a fight out for whatever factions it's playing.
pub fn duel_kinds(base: &Game, first: &[(usize, u32)], second: &[(usize, u32)], tactics: u8, trial: u64, sw: Switches) -> DuelResult {
    Duel::new(base, first, second, tactics, trial, sw).run()
}

/// A duel still to be fought (`duel_kinds`). Everything it needs is its own,
/// so it can be run on another thread, and it comes out the same wherever
/// it's run. (Its field is only made when it's run: making one takes a
/// thousandth of a second or two.)
pub struct Duel {
    field: FieldLike,
    first: Vec<(usize, u32)>,
    second: Vec<(usize, u32)>,
    tactics: u8,
    trial: u64,
    sw: Switches,
}

impl Duel {
    pub fn new(base: &Game, first: &[(usize, u32)], second: &[(usize, u32)], tactics: u8, trial: u64, sw: Switches) -> Duel {
        Duel { field: FieldLike::of(base), first: first.to_vec(), second: second.to_vec(), tactics, trial, sw }
    }

    /// Fights it to the end.
    ///
    /// As these were fought, the two players of a match weren't told the same of
    /// the same matchup. Player 1's units were always on the west and made
    /// first, and the tactical layer made its small decisions on its player's
    /// own ticks: player 2's at the start, when nobody on the field could see
    /// yet, and six ticks on; player 1's three ticks in. Firebats against
    /// Firebats scored 315 in 1000 for player 1's bot and 576 for player 2's,
    /// Siege Tanks against Firebats 488 and 868. An `even` duel is the same
    /// fight whichever player asks: whoever runs the tactical layer is on the
    /// west and made first in an even-numbered trial, on the east and made
    /// second in an odd one, the field sees before it starts, and the small
    /// decisions are on the same ticks for either.
    pub fn run(self) -> DuelResult {
        let Duel { field, first, second, tactics, trial, sw } = self;
        let mut rng = Rng::new(trial * 977 + 5);
        let mut g = field.make(64, 40);
        let (wp, ep) = ((14 + rng.below(4) as i32, 16 + rng.below(9) as i32), (33 + rng.below(4) as i32, 16 + rng.below(9) as i32));
        let even = sw.even && (tactics == 1 || tactics == 2);
        let swap = if even { (tactics == 1) != trial.is_multiple_of(2) } else { sw.swap_sides };
        let (wp, ep) = if swap { (ep, wp) } else { (wp, ep) };
        let mut ids = [Vec::new(), Vec::new()];
        let mut sides = [(0, &first, wp), (1, &second, ep)];
        if even && swap {
            // (The side on the west is made first.)
            sides.reverse();
        }
        for (i, side, at) in sides {
            for (j, (kind, n)) in side.iter().enumerate() {
                // Support and big units behind the front line.
                let back = if (i == 0) == (wp.0 < ep.0) { -(j as i32) * 3 } else { j as i32 * 3 };
                ids[i].extend(place_kind(&mut g, i as u8 + 1, *kind, *n, (at.0 + back, at.1)));
            }
        }
        if even {
            g.see_now();
        }
        let health = |g: &Game, p: u8| -> i64 { g.world.units.iter().filter(|u| u.owner == p).map(|u| g.fighter(u.id).map_or(0, |f| f.hp.max(0))).sum() };
        let start = [health(&g, 1).max(1), health(&g, 2).max(1)];
        let (wt, et) = (Pos::tile_center(wp.0, wp.1), Pos::tile_center(ep.0, ep.1));
        g.order_attack_move(&ids[0], et);
        g.order_attack_move(&ids[1], wt);
        let mut side = (tactics == 1 || tactics == 2).then(|| {
            let intel = Intel::new(&g, tactics);
            let mut t = Tactics::new(&g, &intel, trial);
            if sw.level > 0 {
                t.set_level(sw.level);
            }
            t.pull_back = sw.pull_back;
            t.focus = sw.focus;
            t.kite = sw.kite;
            if even {
                t.skirmish_phase = Some(0);
            }
            (intel, t, if tactics == 1 { et } else { wt })
        });
        let mut t = 0;
        while t < 90 * TICKS_PER_SECOND && fighting(&g, 1) && fighting(&g, 2) {
            if let Some((intel, tac, objective)) = side.as_mut() {
                tac.skirmish(&mut g, intel, *objective);
            }
            g.step();
            t += 1;
        }
        let left = |p: u8| g.world.units.iter().filter(|u| u.owner == p).count();
        let winner = match (fighting(&g, 1), fighting(&g, 2)) {
            (true, false) => Some(1),
            (false, true) => Some(2),
            _ => None,
        };
        DuelResult { left: [left(1), left(2)], health: [(health(&g, 1) * 1000 / start[0]) as u32, (health(&g, 2) * 1000 / start[1]) as u32], winner }
    }
}

/// A fight with the tactical layer running both sides, each at its own level
/// (bot v2's is 2, bot v3's is 3): what one round of small decisions is worth
/// against the last. Returns as `duel` does.
pub fn duel_levels(base: &Game, first: &[(usize, u32)], second: &[(usize, u32)], levels: [u8; 2], trial: u64, seconds: u32) -> DuelResult {
    let mut rng = Rng::new(trial * 977 + 5);
    let mut g = field_like(base, 64, 40);
    let (wp, ep) = ((14 + rng.below(4) as i32, 16 + rng.below(9) as i32), (33 + rng.below(4) as i32, 16 + rng.below(9) as i32));
    let mut ids = [Vec::new(), Vec::new()];
    for (i, (side, at)) in [(first, wp), (second, ep)].into_iter().enumerate() {
        for (j, (kind, n)) in side.iter().enumerate() {
            let back = if i == 0 { -(j as i32) * 3 } else { j as i32 * 3 };
            ids[i].extend(place_kind(&mut g, i as u8 + 1, *kind, *n, (at.0 + back, at.1)));
        }
    }
    let health = |g: &Game, p: u8| -> i64 { g.world.units.iter().filter(|u| u.owner == p).map(|u| g.fighter(u.id).map_or(0, |f| f.hp.max(0))).sum() };
    let start = [health(&g, 1).max(1), health(&g, 2).max(1)];
    let (wt, et) = (Pos::tile_center(wp.0, wp.1), Pos::tile_center(ep.0, ep.1));
    g.order_attack_move(&ids[0], et);
    g.order_attack_move(&ids[1], wt);
    let mut sides: Vec<(Intel, Tactics, Pos)> = [(1u8, et), (2u8, wt)]
        .into_iter()
        .map(|(p, objective)| {
            let intel = Intel::new(&g, p);
            let mut t = Tactics::new(&g, &intel, trial + p as u64);
            t.set_level(levels[p as usize - 1]);
            (intel, t, objective)
        })
        .collect();
    let mut t = 0;
    while t < seconds * TICKS_PER_SECOND && fighting(&g, 1) && fighting(&g, 2) {
        for (intel, tac, objective) in sides.iter_mut() {
            tac.skirmish(&mut g, intel, *objective);
        }
        g.step();
        t += 1;
    }
    let left = |p: u8| g.world.units.iter().filter(|u| u.owner == p).count();
    let winner = match (fighting(&g, 1), fighting(&g, 2)) {
        (true, false) => Some(1),
        (false, true) => Some(2),
        _ => None,
    };
    DuelResult { left: [left(1), left(2)], health: [(health(&g, 1) * 1000 / start[0]) as u32, (health(&g, 2) * 1000 / start[1]) as u32], winner }
}
