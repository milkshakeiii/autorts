//! Even fights on a flat field, to see what the tactical layer's small decisions
//! are worth: it runs one side, and the units' own reflexes run the other.

use autorts_sim::fights::{FieldLike, flat_game, place_kind};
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
    pub changes: bool,
}

impl Default for Switches {
    fn default() -> Switches {
        Switches { pull_back: true, focus: true, kite: true, changes: true }
    }
}

/// How a duel ended: the units each player has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuelResult {
    pub left: [usize; 2],
    /// The player with fighting units left when the other has none.
    pub winner: Option<u8>,
}

fn fighting(g: &Game, p: u8) -> bool {
    g.world.units.iter().any(|u| u.owner == p && crate::intel::kind_power(g, u.kind) > 0)
}

/// One fight: player 1's units (`first`) against player 2's (`second`), each
/// ordered to attack toward the other. `tactics` is the player the tactical layer
/// runs: 1, 2, or 0 for neither. Each `trial` starts from slightly different places.
///
/// It's the same fight whichever of the two the tactical layer runs: that side is on the west and
/// made first in an even-numbered trial, and on the east and made second in an odd one, and the
/// field sees before it starts. (With player 1's units always on the west and made first, Firebats
/// against Firebats scored 315 in 1000 for player 1 and 576 for player 2.)
pub fn duel(first: Side, second: Side, tactics: u8, trial: u64, sw: Switches) -> DuelResult {
    let base = flat_game(2, 2);
    let kinds = |side: Side| -> Vec<(usize, u32)> {
        side.iter().map(|(id, n)| (base.world.kind_index(id).unwrap_or_else(|| panic!("no unit kind {id}")), *n)).collect()
    };
    let (first, second) = (kinds(first), kinds(second));
    let mut rng = Rng::new(trial * 977 + 5);
    let mut g = FieldLike::of(&base).make(64, 40);
    let (wp, ep) = ((14 + rng.below(4) as i32, 16 + rng.below(9) as i32), (33 + rng.below(4) as i32, 16 + rng.below(9) as i32));
    let swap = (tactics != 2) != trial.is_multiple_of(2);
    let (wp, ep) = if swap { (ep, wp) } else { (wp, ep) };
    let mut ids = [Vec::new(), Vec::new()];
    let mut sides = [(0, &first, wp), (1, &second, ep)];
    if swap {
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
    g.see_now();
    let (wt, et) = (Pos::tile_center(wp.0, wp.1), Pos::tile_center(ep.0, ep.1));
    g.order_attack_move(&ids[0], et);
    g.order_attack_move(&ids[1], wt);
    let mut side = (tactics == 1 || tactics == 2).then(|| {
        let intel = Intel::new(&g, tactics);
        let mut t = Tactics::new(&g, &intel, trial);
        t.pull_back = sw.pull_back;
        t.focus = sw.focus;
        t.kite = sw.kite;
        t.changes = sw.changes;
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
    DuelResult { left: [left(1), left(2)], winner }
}
