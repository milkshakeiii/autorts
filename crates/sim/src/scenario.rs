//! Ready-made situations on the demo map, for tests, the speed bench and the
//! client's movement demo.

use crate::data::Faction;
use crate::test_factions::{TERRAN_TOML, ZERG_TOML};
use crate::map::{DEMO_MAP, Map};
use crate::rng::Rng;
use crate::terrain::Pos;
use crate::world::World;

/// The demo map with every Terran and Zerg unit type.
pub fn demo_world() -> World {
    let terran = Faction::parse(TERRAN_TOML).expect("terran data");
    let zerg = Faction::parse(ZERG_TOML).expect("zerg data");
    World::with_factions(Map::parse(DEMO_MAP).expect("demo map"), &[&terran, &zerg])
}

/// Spawns `n` units of a kind in a loose block around a tile, for an owner.
pub fn spawn_block(w: &mut World, kind: &str, owner: u8, tx: i32, ty: i32, n: usize) -> Vec<u32> {
    let k = w.kind_index(kind).unwrap_or_else(|| panic!("no unit kind {kind}"));
    let side = (n as f64).sqrt().ceil() as i32;
    (0..n as i32)
        .map(|i| {
            let p = Pos::tile_center(tx, ty);
            let step = 20 * crate::terrain::SUB;
            w.spawn(k, owner, Pos::new(p.x + (i % side - side / 2) * step, p.y + (i / side - side / 2) * step))
        })
        .collect()
}

/// A group in the movement demo, and the tile it heads for first.
pub struct DemoGroup {
    pub ids: Vec<u32>,
    pub first: (i32, i32),
}

/// The movement demo: groups of both test factions crossing the demo map. Player 1 is
/// Terran (top left), player 2 Zerg (bottom right).
pub fn movement_demo() -> (World, Vec<DemoGroup>) {
    let mut w = demo_world();
    let groups = vec![
        // Marines from the lake's east shore, around the lake and up the main ramp.
        DemoGroup { ids: spawn_block(&mut w, "marine", 1, 58, 48, 12), first: (12, 13) },
        // A Drone from its main, down to the water and out to the lake's matter.
        DemoGroup { ids: spawn_block(&mut w, "drone", 2, 82, 82, 1), first: (47, 47) },
        // A Wraith straight across to the Zerg main.
        DemoGroup { ids: spawn_block(&mut w, "wraith", 1, 13, 14, 1), first: (82, 84) },
        DemoGroup { ids: spawn_block(&mut w, "zergling", 2, 60, 70, 12), first: (36, 30) },
        DemoGroup { ids: spawn_block(&mut w, "siege_tank", 1, 36, 30, 2), first: (40, 62) },
        DemoGroup { ids: spawn_block(&mut w, "ultralisk", 2, 60, 66, 2), first: (20, 46) },
        DemoGroup { ids: spawn_block(&mut w, "mutalisk", 2, 80, 80, 3), first: (14, 12) },
        DemoGroup { ids: spawn_block(&mut w, "vulture", 1, 30, 36, 4), first: (66, 80) },
        DemoGroup { ids: spawn_block(&mut w, "hydralisk", 2, 70, 60, 6), first: (12, 46) },
    ];
    for g in &groups {
        w.order_move(&g.ids, Pos::tile_center(g.first.0, g.first.1));
    }
    (w, groups)
}

/// Every 30 seconds, sends each group somewhere new on the map.
pub fn demo_wander(w: &mut World, groups: &[DemoGroup], rng: &mut Rng) {
    if w.tick == 0 || !w.tick.is_multiple_of(30 * crate::world::TICKS_PER_SECOND as u64) {
        return;
    }
    let (mw, mh) = (w.map.width() as u64, w.map.height() as u64);
    for g in groups {
        let tx = rng.below(mw) as i32;
        let ty = rng.below(mh) as i32;
        w.order_move(&g.ids, Pos::tile_center(tx, ty));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Tile;
    use crate::terrain::{SUB, TILE};

    fn tile_at(w: &World, p: Pos) -> Tile {
        let (x, y) = p.tile();
        w.map.tile(x as usize, y as usize)
    }

    fn run_until_still(w: &mut World, ids: &[u32], max_ticks: u32, mut each: impl FnMut(&World)) {
        for _ in 0..max_ticks {
            w.step();
            each(w);
            if ids.iter().all(|&id| !w.unit(id).unwrap().is_moving()) {
                return;
            }
        }
        panic!("units still moving after {max_ticks} ticks");
    }

    #[test]
    fn drone_swims_to_the_lake_matter() {
        let mut w = demo_world();
        let ids = spawn_block(&mut w, "drone", 2, 82, 82, 1);
        let target = Pos::tile_center(47, 47);
        w.order_move(&ids, target);
        let mut swam = false;
        run_until_still(&mut w, &ids, 24 * 120, |w| swam |= tile_at(w, w.unit(ids[0]).unwrap().pos) == Tile::Water);
        let p = w.unit(ids[0]).unwrap().pos;
        assert!(swam, "the drone went through water");
        assert!(p.dist(target) <= TILE as i64, "the drone reached the water between the lake's matter: {p:?}");
    }

    #[test]
    fn marine_walks_around_the_lake_and_up_the_main_ramp() {
        let mut w = demo_world();
        let ids = spawn_block(&mut w, "marine", 1, 58, 48, 1);
        let target = Pos::tile_center(12, 14);
        w.order_move(&ids, target);
        let mut on_ramp = false;
        run_until_still(&mut w, &ids, 24 * 120, |w| {
            let t = tile_at(w, w.unit(ids[0]).unwrap().pos);
            assert!(!matches!(t, Tile::Water | Tile::Cliff | Tile::Matter | Tile::Energy), "a marine stood on {t:?}");
            on_ramp |= t == Tile::Ramp;
        });
        assert!(on_ramp, "it went up the ramp");
        assert!(w.unit(ids[0]).unwrap().pos.dist(target) <= 16 * SUB as i64);
        assert_eq!(tile_at(&w, w.unit(ids[0]).unwrap().pos), Tile::High, "it ended on the main's high ground");
    }

    #[test]
    fn wraith_flies_straight() {
        let mut w = demo_world();
        let ids = spawn_block(&mut w, "wraith", 1, 13, 14, 1);
        let start = w.unit(ids[0]).unwrap().pos;
        let target = Pos::tile_center(82, 84);
        w.order_move(&ids, target);
        let (ax, ay, bx, by) = (start.x as i64, start.y as i64, target.x as i64, target.y as i64);
        let len = start.dist(target);
        let mut worst = 0;
        run_until_still(&mut w, &ids, 24 * 120, |w| {
            let p = w.unit(ids[0]).unwrap().pos;
            // Distance from the straight line between start and target.
            let off = ((bx - ax) * (ay - p.y as i64) - (ax - p.x as i64) * (by - ay)).abs() / len;
            worst = worst.max(off);
        });
        assert!(worst <= SUB as i64, "the wraith strayed {} px from the straight line", worst as f64 / SUB as f64);
        // It stops once its circle (its sprite's, 31 px) is over the target.
        let r = w.kinds[w.unit(ids[0]).unwrap().kind].radius as i64;
        assert!(w.unit(ids[0]).unwrap().pos.dist(target) <= r + 2 * SUB as i64);
    }

    #[test]
    fn a_group_arrives_without_stacking() {
        let mut w = demo_world();
        let ids = spawn_block(&mut w, "marine", 1, 40, 70, 12);
        let target = Pos::tile_center(30, 40);
        w.order_move(&ids, target);
        run_until_still(&mut w, &ids, 24 * 120, |_| {});
        let ps: Vec<Pos> = ids.iter().map(|&id| w.unit(id).unwrap().pos).collect();
        let r = 8 * SUB as i64;
        for (a, pa) in ps.iter().enumerate() {
            assert!(pa.dist(target) < 5 * TILE as i64, "marine {a} stopped far from the target");
            for pb in &ps[a + 1..] {
                assert!(pa.dist(*pb) >= r * 3 / 2, "two marines overlap: {} px apart", pa.dist(*pb) as f64 / SUB as f64);
            }
        }
    }

    #[test]
    fn same_seed_same_positions_after_ten_minutes() {
        let run = || {
            let (mut w, groups) = movement_demo();
            let mut rng = Rng::new(42);
            for _ in 0..10 * 60 * 24 {
                demo_wander(&mut w, &groups, &mut rng);
                w.step();
            }
            w.state_hash()
        };
        let a = run();
        assert_eq!(a, run());
        // And a different seed gives a different match.
        let (mut w, groups) = movement_demo();
        let mut rng = Rng::new(43);
        for _ in 0..10 * 60 * 24 {
            demo_wander(&mut w, &groups, &mut rng);
            w.step();
        }
        assert_ne!(a, w.state_hash());
    }
}
