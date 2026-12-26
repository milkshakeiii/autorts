//! For the tests of the tactical layer's parts: a match just begun, and two sides to set beside each other.

use super::*;
pub(super) use autorts_sim::test_factions::TestFaction::{self, Terran, Zerg};
use crate::Bot;
use crate::matches::Setup;
use autorts_sim::game::MAPS;

/// The maps that are exactly their own image: one mirrored, one turned half way round.
pub(super) const EVEN: [&str; 2] = ["two-fronts", "causeways"];

/// A match just begun, and what turns a place into its twin on the other side. Both test
/// factions are in it, whichever two are played (in a match only those are): a test sets down
/// what it needs of either, a Sunken Colony for a Vulture to go round, say.
pub(super) fn begun(map: &str, factions: [TestFaction; 2]) -> (Game, [Bot; 2], impl Fn(Pos) -> Pos + Copy) {
    let s = Setup::test(factions, ["v5", "v5"], 1, 5);
    let (_, text, resources) = MAPS.iter().find(|m| m.0 == map).unwrap();
    let players = factions.map(|f| TestFaction::ALL.iter().position(|a| *a == f).unwrap());
    let g = Game::on_map_with(text, resources, autorts_sim::test_factions::both(), &players).unwrap();
    let bots = s.bots_for(&g).unwrap();
    let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
    let mirrored = bots[0].intel.home.y == bots[1].intel.home.y;
    (g, bots, move |p: Pos| Pos::new(w - p.x, if mirrored { p.y } else { h - p.y }))
}

pub(super) fn kind(g: &Game, id: &str) -> usize {
    g.world.kind_index(id).unwrap()
}

/// A place so many tiles from another, as the crow flies: `ahead` toward the enemy's home, and
/// `across` to the left of that as the first side has it.
pub(super) fn off(from: Pos, toward: Pos, ahead: i64, across: i64) -> Pos {
    let d = from.dist(toward).max(1);
    let (dx, dy) = ((toward.x - from.x) as i64, (toward.y - from.y) as i64);
    Pos::new(from.x + ((dx * ahead - dy * across) * T / d) as i32, from.y + ((dy * ahead + dx * across) * T / d) as i32)
}

/// What each side knows and has in hand, by its own look at the field now.
pub(super) fn each_looks(g: &mut Game, bots: &mut [Bot; 2]) {
    g.see_now();
    for b in bots.iter_mut() {
        b.intel.update(g);
    }
}

/// Where some units are.
pub(super) fn places(g: &Game, ids: &[u32]) -> Vec<Pos> {
    ids.iter().map(|&id| g.world.unit(id).unwrap().pos).collect()
}
