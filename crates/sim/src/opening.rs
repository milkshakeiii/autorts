//! A scripted opening: a simple build-order player for either test faction. It keeps
//! workers coming, keeps supply ahead, puts up a short list of buildings at set
//! worker counts, expands, and staffs energy buildings. For testing only: it was stage 3's check
//! of the economy, and isn't one of the bots (`autorts_bot`).

use crate::data::{Cost, Resource};
use crate::game::{Game, Job, dist_to_rect};
use crate::map::Tile;
use crate::terrain::{Pos, TILE};

/// One step of a build order: at this many workers, put up this building.
#[derive(Clone, Debug)]
pub struct Step {
    pub workers: usize,
    pub building: &'static str,
    pub site: Site,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// Somewhere near the main.
    Main,
    /// On the next free expansion spot.
    Expansion,
    /// On a free energy node near a base.
    Energy,
}

pub struct Opening {
    pub player: u8,
    pub worker: &'static str,
    pub supply_building: Option<&'static str>,
    pub supply_unit: Option<&'static str>,
    pub steps: Vec<Step>,
    pub max_workers: usize,
    done: usize,
}

impl Opening {
    /// Brood War-like standard Terran: Barracks, Refinery, expand, more gas, a third.
    pub fn terran(player: u8) -> Opening {
        use Site::*;
        Opening {
            player,
            worker: "scv",
            supply_building: Some("supply_depot"),
            supply_unit: None,
            steps: vec![
                Step { workers: 11, building: "barracks", site: Main },
                Step { workers: 12, building: "refinery", site: Energy },
                Step { workers: 15, building: "command_center", site: Expansion },
                Step { workers: 20, building: "factory", site: Main },
                Step { workers: 24, building: "refinery", site: Energy },
                Step { workers: 34, building: "command_center", site: Expansion },
                Step { workers: 40, building: "refinery", site: Energy },
            ],
            max_workers: 60,
            done: 0,
        }
    }

    /// Brood War-like standard Zerg: pool, gas, expand, more gas, a third.
    pub fn zerg(player: u8) -> Opening {
        use Site::*;
        Opening {
            player,
            worker: "drone",
            supply_building: None,
            supply_unit: Some("overlord"),
            steps: vec![
                Step { workers: 9, building: "spawning_pool", site: Main },
                Step { workers: 10, building: "extractor", site: Energy },
                Step { workers: 12, building: "hatchery", site: Expansion },
                Step { workers: 22, building: "extractor", site: Energy },
                Step { workers: 30, building: "hatchery", site: Expansion },
                Step { workers: 38, building: "extractor", site: Energy },
            ],
            max_workers: 60,
            done: 0,
        }
    }

    /// Plays one decision round. Call it every half second or so.
    pub fn act(&mut self, g: &mut Game) {
        let p = self.player;
        let fi = g.player(p).faction;
        let Some(worker_kind) = g.unit_kind_index(fi, self.worker) else { return };
        let workers = g.count_units(p, worker_kind);

        // The build order. When the next building is due, save up for it rather
        // than spending on workers. A step with nowhere to go is skipped.
        let mut saving = false;
        if let Some(step) = self.steps.get(self.done).cloned()
            && workers >= step.workers
            && let Some(kind) = g.building_kind_index(fi, step.building)
        {
            let cost = g.building_kinds[kind].cost;
            let pending = g.tasks.values().any(|t| matches!(t, crate::game::Task::Build { kind: k, .. } if *k == kind));
            if !pending {
                match self.site(g, kind, step.site) {
                    None => self.done += 1,
                    Some(_) if !self.afford(g, cost) => saving = true,
                    Some((x, y)) => {
                        if g.order_build(p, kind, x, y).is_ok() {
                            self.done += 1;
                        }
                    }
                }
            }
        }

        // Supply ahead: about one production round's worth spare, counting what's
        // queued but not started. If supply is due and can't be paid for yet, save.
        let pl = g.player(p);
        let cap = pl.supply_cap2;
        let committed = pl.supply_used2 + self.supply_queued(g);
        let max2 = (g.rules.max_supply * 2.0) as u32;
        let halls = self.halls(g).len() as u32;
        let spare_wanted = 2 * (2 + 2 * halls);
        let supply_coming = self.supply_coming(g);
        if cap < max2 && committed + spare_wanted > cap + supply_coming && !self.add_supply(g) {
            saving = true;
        }

        // Workers, while there's supply for them now (a queued unit is paid for, so
        // queuing one that can't start just ties up money).
        let want = self.worker_target(g).min(self.max_workers);
        if !saving && workers < want {
            for b in self.halls(g) {
                let Some(bd) = g.building(b) else { continue };
                if bd.queue.len() + bd.active.len() >= g.building_kinds[bd.kind].slots as usize {
                    continue;
                }
                let pl = g.player(p);
                if pl.supply_used2 + self.supply_queued(g) + g.units[worker_kind].supply2 > pl.supply_cap2 {
                    break;
                }
                if !self.afford(g, g.units[worker_kind].cost) {
                    break;
                }
                let job = if self.energy_short(g) > 0 { Resource::Energy } else { Resource::Matter };
                let _ = g.queue_train(b, worker_kind, Some(job));
            }
        }

        self.replace_dry_energy(g);

        // Staff energy buildings: three each.
        let mut short = self.energy_short(g);
        if short > 0 {
            let ids: Vec<u32> = g.jobs.iter().filter(|(_, r)| **r == Resource::Matter).map(|(id, _)| *id).collect();
            for id in ids {
                if short == 0 {
                    break;
                }
                if g.world.unit(id).is_some_and(|u| u.owner == p) && matches!(g.tasks.get(&id), Some(crate::game::Task::Gather { .. }) | Some(crate::game::Task::Idle)) {
                    g.set_job(id, Resource::Energy);
                    short -= 1;
                }
            }
        }
    }

    /// The player's finished main buildings (ones that take matter and train workers).
    fn halls(&self, g: &Game) -> Vec<u32> {
        let fi = g.player(self.player).faction;
        let wk = g.unit_kind_index(fi, self.worker);
        g.buildings
            .iter()
            .filter(|b| b.owner == self.player && b.complete && wk.is_some_and(|w| g.building_kinds[b.kind].trains.contains(&w)))
            .map(|b| b.id)
            .collect()
    }

    /// Two workers per matter patch near a finished main, plus three per finished
    /// energy building.
    fn worker_target(&self, g: &Game) -> usize {
        let mut n = 0;
        for b in self.halls(g) {
            let c = g.building_center(g.building(b).unwrap());
            n += 2 * g.nodes.iter().filter(|nd| nd.resource == Resource::Matter && nd.remaining_milli > 0 && dist_to_rect(c, rect_px(nd.rect)) < 10 * TILE as i64).count();
        }
        n + 3 * self.energy_buildings(g)
    }

    /// Finished energy buildings whose node still has energy.
    fn energy_buildings(&self, g: &Game) -> usize {
        g.buildings.iter().filter(|b| b.owner == self.player && b.complete && self.live_energy(g, b)).count()
    }

    fn live_energy(&self, g: &Game, b: &crate::game::Building) -> bool {
        g.building_kinds[b.kind].on_node == Some(Resource::Energy) && b.node.is_some_and(|n| g.nodes[n].remaining_milli > 0)
    }

    /// Replaces an energy building whose node ran dry: keeps as many working as the
    /// build order has put up so far.
    fn replace_dry_energy(&self, g: &mut Game) {
        let wanted = self.steps[..self.done].iter().filter(|s| s.site == Site::Energy).count();
        let Some(step) = self.steps.iter().find(|s| s.site == Site::Energy) else { return };
        let fi = g.player(self.player).faction;
        let Some(kind) = g.building_kind_index(fi, step.building) else { return };
        let pending = g.tasks.values().any(|t| matches!(t, crate::game::Task::Build { kind: k, .. } if *k == kind));
        let live = g.buildings.iter().filter(|b| b.owner == self.player && self.live_energy(g, b)).count();
        if pending || live >= wanted || !self.afford(g, g.building_kinds[kind].cost) {
            return;
        }
        if let Some((x, y)) = self.site(g, kind, Site::Energy) {
            let _ = g.order_build(self.player, kind, x, y);
        }
    }

    /// How many more workers the energy buildings want.
    fn energy_short(&self, g: &Game) -> usize {
        let on_energy = g.jobs.iter().filter(|(id, r)| **r == Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == self.player)).count();
        (3 * self.energy_buildings(g)).saturating_sub(on_energy)
    }

    fn supply_coming(&self, g: &Game) -> u32 {
        let p = self.player;
        let mut n = 0;
        for b in &g.buildings {
            if b.owner != p {
                continue;
            }
            if !b.complete {
                n += g.building_kinds[b.kind].supply_provided2;
            }
            for j in b.queue.iter().chain(b.active.iter().map(|a| &a.job)) {
                if let Job::Train { kind, .. } = j {
                    n += g.units[*kind].supply_provided2;
                }
            }
        }
        for t in g.tasks.values() {
            if let crate::game::Task::Build { kind, .. } = t {
                n += g.building_kinds[*kind].supply_provided2;
            }
        }
        n
    }

    /// Money promised to buildings whose workers are on their way (it's paid when
    /// the building is put down).
    fn reserved(&self, g: &Game) -> Cost {
        g.promised(self.player)
    }

    /// Whether this can be paid for on top of what's promised.
    fn afford(&self, g: &Game, c: Cost) -> bool {
        let r = self.reserved(g);
        g.player(self.player).can_afford(Cost { matter: c.matter + r.matter, energy: c.energy + r.energy })
    }

    /// Supply taken by units queued but not yet started.
    fn supply_queued(&self, g: &Game) -> u32 {
        g.buildings
            .iter()
            .filter(|b| b.owner == self.player)
            .flat_map(|b| b.queue.iter())
            .map(|j| if let Job::Train { kind, .. } = j { g.units[*kind].supply2 } else { 0 })
            .sum()
    }

    /// Orders more supply. Returns whether it managed to.
    fn add_supply(&self, g: &mut Game) -> bool {
        let p = self.player;
        let fi = g.player(p).faction;
        if let Some(name) = self.supply_building
            && let Some(kind) = g.building_kind_index(fi, name)
            && self.afford(g, g.building_kinds[kind].cost)
            && let Some((x, y)) = self.site(g, kind, Site::Main)
        {
            return g.order_build(p, kind, x, y).is_ok();
        }
        if let Some(name) = self.supply_unit
            && let Some(kind) = g.unit_kind_index(fi, name)
            && self.afford(g, g.units[kind].cost)
        {
            // The least busy hall.
            let mut halls = self.halls(g);
            halls.sort_by_key(|&b| g.building(b).map_or(usize::MAX, |bd| bd.queue.len() + bd.active.len()));
            if let Some(&b) = halls.first() {
                return g.queue_train(b, kind, None).is_ok();
            }
        }
        false
    }

    /// Where to put a building.
    fn site(&self, g: &Game, kind: usize, site: Site) -> Option<(i32, i32)> {
        let p = self.player;
        let main = g.start_tile(p)?;
        match site {
            Site::Expansion => {
                let taken = |x: i32, y: i32| g.buildings.iter().any(|b| b.x == x && b.y == y);
                let mut spots: Vec<(i32, i32)> = g.base_spots().into_iter().filter(|&(x, y)| !taken(x, y) && g.can_place(p, kind, x, y)).collect();
                spots.sort_by_key(|&(x, y)| (x - main.0).pow(2) + (y - main.1).pow(2));
                spots.first().copied()
            }
            Site::Energy => {
                // The free energy node nearest any of this player's mains.
                let halls: Vec<Pos> = self.halls(g).iter().map(|&b| g.building_center(g.building(b).unwrap())).collect();
                g.nodes
                    .iter()
                    .filter(|n| n.resource == Resource::Energy && n.building.is_none() && g.can_place(p, kind, n.rect.0, n.rect.1))
                    .min_by_key(|n| halls.iter().map(|h| dist_to_rect(*h, rect_px(n.rect))).min().unwrap_or(i64::MAX))
                    .map(|n| (n.rect.0, n.rect.1))
            }
            Site::Main => {
                let k = &g.building_kinds[kind];
                let (w, h) = (k.w, k.h);
                // Spiral outward from the main, keeping a tile clear all round so paths
                // stay open, and staying out of the resource lines.
                for r in 3i32..20 {
                    for dy in -r..=r {
                        for dx in -r..=r {
                            if dx.abs() != r && dy.abs() != r {
                                continue;
                            }
                            let (x, y) = (main.0 + 2 + dx, main.1 + 1 + dy);
                            if g.can_place(p, kind, x, y) && clear_around(g, x, y, w, h) {
                                return Some((x, y));
                            }
                        }
                    }
                }
                None
            }
        }
    }
}

fn rect_px(r: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (r.0 * TILE, r.1 * TILE, r.2 * TILE, r.3 * TILE)
}

/// No buildings, resources, cliffs, ramps or water in a one-tile ring around the
/// footprint, and no resources within three tiles.
fn clear_around(g: &Game, x: i32, y: i32, w: i32, h: i32) -> bool {
    let map = &g.world.map;
    for ty in y - 3..y + h + 3 {
        for tx in x - 3..x + w + 3 {
            if tx < 0 || ty < 0 || tx >= map.width() as i32 || ty >= map.height() as i32 {
                continue;
            }
            let t = map.tile(tx as usize, ty as usize);
            if matches!(t, Tile::Matter | Tile::Energy) {
                return false;
            }
            let ring = tx >= x - 1 && tx <= x + w && ty >= y - 1 && ty <= y + h;
            if ring && (g.world.is_blocked(tx, ty) || matches!(t, Tile::Cliff | Tile::Ramp | Tile::Water)) {
                return false;
            }
        }
    }
    true
}

/// A snapshot of a player's economy.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub minute: u32,
    pub workers: usize,
    /// Workers whose job is matter.
    pub matter_workers: usize,
    /// Finished energy buildings with energy left.
    pub energy_buildings: usize,
    /// The fewest of them at any tick in the minute before: fewer than now when one ran
    /// dry and was replaced.
    pub energy_buildings_least: usize,
    pub matter_gathered: u64,
    pub energy_gathered: u64,
    pub bases: usize,
}

/// One tick of a game played by scripted openings: each decides every half second.
pub fn step(g: &mut Game, openings: &mut [Opening]) {
    if (g.world.tick + 1).is_multiple_of(12) {
        for o in openings.iter_mut() {
            o.act(g);
        }
    }
    g.step();
}

/// The two openings of the standard match.
pub fn demo_openings() -> Vec<Opening> {
    vec![Opening::terran(1), Opening::zerg(2)]
}

/// Plays both openings for `minutes`, taking a snapshot of each player at the end
/// of every minute.
pub fn run_openings(minutes: u32) -> (Game, Vec<Vec<Snapshot>>) {
    let mut g = Game::demo();
    let mut openings = demo_openings();
    let mut shots = vec![Vec::new(), Vec::new()];
    let per_min = 60 * crate::world::TICKS_PER_SECOND as u64;
    let mut least = vec![usize::MAX; openings.len()];
    for t in 1..=minutes as u64 * per_min {
        step(&mut g, &mut openings);
        for (i, o) in openings.iter().enumerate() {
            least[i] = least[i].min(o.energy_buildings(&g));
        }
        if t % per_min == 0 {
            for (i, o) in openings.iter().enumerate() {
                let pl = g.player(o.player);
                let fi = pl.faction;
                let wk = g.unit_kind_index(fi, o.worker).unwrap();
                shots[i].push(Snapshot {
                    minute: (t / per_min) as u32,
                    workers: g.world.units.iter().filter(|u| u.owner == o.player && u.kind == wk).count(),
                    matter_workers: g.jobs.iter().filter(|(id, r)| **r == Resource::Matter && g.world.unit(**id).is_some_and(|u| u.owner == o.player)).count(),
                    energy_buildings: o.energy_buildings(&g),
                    energy_buildings_least: std::mem::replace(&mut least[i], usize::MAX),
                    matter_gathered: pl.gathered_matter_milli / 1000,
                    energy_gathered: pl.gathered_energy_milli / 1000,
                    bases: o.halls(&g).len(),
                });
            }
        }
    }
    (g, shots)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stage 3 economy check: both scripted openings, nine minutes, against
    /// Brood War-like expectations (see FIRST_PLAYABLE.md, stage 3 results).
    #[test]
    fn both_openings_have_a_brood_war_like_economy() {
        let (_, shots) = run_openings(9);
        for (name, s) in [("Terran", &shots[0]), ("Zerg", &shots[1])] {
            let at = |m: u32| &s[m as usize - 1];
            assert!((14..=20).contains(&at(3).workers), "{name}: {} workers at 3:00", at(3).workers);
            assert!((40..=60).contains(&at(9).workers), "{name}: {} workers at 9:00", at(9).workers);
            assert_eq!(at(9).bases, 3, "{name}: has taken two expansions by 9:00");
            for m in 3..=9 {
                let (a, b) = (at(m - 1), at(m));
                // Matter per matter worker per minute (Brood War: 64 to 75 for a worker
                // alone on a patch).
                let per_worker = (b.matter_gathered - a.matter_gathered) as f64 / ((a.matter_workers + b.matter_workers) as f64 / 2.0);
                assert!((50.0..=80.0).contains(&per_worker), "{name}: {per_worker:.0} matter a worker in minute {m}");
                // Energy per energy building with 3 workers, in minutes when the count
                // of them didn't change, not even for a while as one ran dry and was
                // replaced (Brood War: 240 to 296 gas with 3 workers).
                if a.energy_buildings == b.energy_buildings && b.energy_buildings_least == b.energy_buildings && a.energy_buildings > 0 {
                    let per_building = (b.energy_gathered - a.energy_gathered) as f64 / b.energy_buildings as f64;
                    assert!((240.0..=320.0).contains(&per_building), "{name}: {per_building:.0} energy a building in minute {m}");
                }
            }
        }
    }

    #[test]
    fn the_openings_repeat_exactly() {
        let (g1, s1) = run_openings(3);
        let (g2, s2) = run_openings(3);
        assert_eq!(s1, s2);
        assert_eq!(g1.world.state_hash(), g2.world.state_hash());
    }
}
