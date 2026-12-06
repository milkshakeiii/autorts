//! The build-order layer: follows a plan (see `plans`). It keeps workers and supply
//! coming, puts up the plan's buildings in order and replaces the ones it loses,
//! trains an army in the plan's proportions, researches, adds production when money
//! piles up, and reacts when the enemy shows invisibility.

use std::collections::VecDeque;

use autorts_sim::data::{Cost, Resource};
use autorts_sim::game::{Game, Job, Refusal, Task, dist_to_rect};
use autorts_sim::map::Tile;
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{Pos, TILE};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::intel::Intel;

/// When a step of a build order is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// With this many workers (counting ones in production).
    Workers(usize),
    /// At this many seconds into the match.
    Time(u32),
}

/// Where a building goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// Somewhere near one of this player's main buildings.
    Main,
    /// On the next free expansion spot.
    Expansion,
    /// On a free energy node near a base.
    Energy,
    /// In front of the base nearest the enemy.
    Defense,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub at: At,
    pub building: &'static str,
    pub site: Site,
}

/// How many of a reaction's building to put up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    One,
    PerBase,
}

/// A build order and what follows it.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub worker: &'static str,
    pub supply_building: Option<&'static str>,
    pub supply_unit: Option<&'static str>,
    pub max_workers: usize,
    /// Main buildings train only workers until there are this many; after that,
    /// one worker at a time each, leaving the other slots for the army.
    pub fast_workers: usize,
    pub steps: Vec<Step>,
    /// The army: units and their shares.
    pub army: Vec<(&'static str, u32)>,
    pub research: Vec<&'static str>,
    /// Production to add when money piles up: the building, and the most to have.
    pub scale: Vec<(&'static str, usize)>,
    /// Buildings to add once the enemy shows a unit that can turn invisible.
    pub detection: Vec<(&'static str, Count)>,
    /// Units to turn into other units: from, into, and how many of every ten.
    pub morphs: Vec<(&'static str, &'static str, u32)>,
    /// A building that shoots, to add when the enemy's army is ahead, and the most
    /// to have.
    pub defense: Option<(&'static str, usize)>,
}

pub struct Builder {
    pub player: u8,
    pub plan: Plan,
    faction: usize,
    next_step: usize,
    /// Buildings to put up, in order.
    todo: VecDeque<(usize, Site)>,
    /// How many of each building kind the plan has called for so far, and where.
    wanted: Vec<(usize, Site)>,
    reacted: bool,
    energy_glut: bool,
    rng: Rng,
}

fn rect_px(r: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (r.0 * TILE, r.1 * TILE, r.2 * TILE, r.3 * TILE)
}

/// No buildings, cliffs, ramps or water in a one-tile ring around the footprint,
/// and no resources within three tiles, so paths and gathering stay open.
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
            if ring && (g.world.is_blocked(tx, ty) || matches!(t, Tile::Cliff | Tile::Ramp | Tile::Water | Tile::Base)) {
                return false;
            }
        }
    }
    true
}

impl Builder {
    pub fn new(g: &Game, player: u8, plan: Plan, seed: u64) -> Builder {
        let faction = g.player(player).faction;
        // The buildings a side starts with count as called for, so they're replaced.
        let mut wanted = vec![(0usize, Site::Main); g.building_kinds.len()];
        for b in g.buildings.iter().filter(|b| b.owner == player) {
            wanted[b.kind] = (wanted[b.kind].0 + 1, Site::Expansion);
        }
        Builder { player, plan, faction, next_step: 0, todo: VecDeque::new(), wanted, reacted: false, energy_glut: false, rng: Rng::new(seed) }
    }

    fn bkind(&self, g: &Game, id: &str) -> Option<usize> {
        g.building_kind_index(self.faction, id)
    }

    fn ukind(&self, g: &Game, id: &str) -> Option<usize> {
        g.unit_kind_index(self.faction, id)
    }

    /// This player's finished main buildings: the ones that train its worker.
    pub fn halls(&self, g: &Game) -> Vec<u32> {
        let wk = self.ukind(g, self.plan.worker);
        g.buildings
            .iter()
            .filter(|b| b.owner == self.player && b.complete && wk.is_some_and(|w| g.building_kinds[b.kind].trains.contains(&w)))
            .map(|b| b.id)
            .collect()
    }

    fn afford(&self, g: &Game, c: Cost) -> bool {
        let r = g.promised(self.player);
        g.player(self.player).can_afford(Cost { matter: c.matter + r.matter, energy: c.energy + r.energy })
    }

    fn live_energy(&self, g: &Game, b: &autorts_sim::game::Building) -> bool {
        g.building_kinds[b.kind].on_node == Some(Resource::Energy) && b.node.is_some_and(|n| g.nodes[n].remaining_milli > 0)
    }

    /// How many of a building kind this player has, started or finished. Energy
    /// buildings on dry nodes don't count.
    fn have(&self, g: &Game, kind: usize) -> usize {
        let energy = g.building_kinds[kind].on_node == Some(Resource::Energy);
        g.buildings.iter().filter(|b| b.owner == self.player && b.kind == kind && (!energy || self.live_energy(g, b))).count()
    }

    fn pending(&self, g: &Game, kind: usize) -> usize {
        g.tasks
            .iter()
            .filter(|(id, t)| matches!(t, Task::Build { kind: k, .. } if *k == kind) && g.world.unit(**id).is_some_and(|u| u.owner == self.player))
            .count()
    }

    fn want(&mut self, kind: usize, site: Site) {
        self.wanted[kind] = (self.wanted[kind].0 + 1, site);
        self.todo.push_back((kind, site));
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

    fn supply_coming(&self, g: &Game) -> u32 {
        let p = self.player;
        let mut n = 0;
        for b in g.buildings.iter().filter(|b| b.owner == p) {
            if !b.complete {
                n += g.building_kinds[b.kind].supply_provided2;
            }
            for j in b.queue.iter().chain(b.active.iter().map(|a| &a.job)) {
                if let Job::Train { kind, .. } = j {
                    n += g.units[*kind].supply_provided2;
                }
            }
        }
        for (id, t) in &g.tasks {
            if let Task::Build { kind, .. } = t
                && g.world.unit(*id).is_some_and(|u| u.owner == p)
            {
                n += g.building_kinds[*kind].supply_provided2;
            }
        }
        n
    }

    /// Orders more supply. Returns whether it managed to.
    fn add_supply(&mut self, g: &mut Game, intel: &Intel) -> bool {
        let p = self.player;
        if let Some(name) = self.plan.supply_building
            && let Some(kind) = self.bkind(g, name)
            && self.afford(g, g.building_kinds[kind].cost)
            && let Some((x, y)) = self.site(g, intel, kind, Site::Main)
        {
            return g.order_build(p, kind, x, y).is_ok();
        }
        if let Some(name) = self.plan.supply_unit
            && let Some(kind) = self.ukind(g, name)
            && self.afford(g, g.units[kind].cost)
        {
            let mut halls = self.halls(g);
            halls.sort_by_key(|&b| g.building(b).map_or(usize::MAX, |bd| bd.queue.len() + bd.active.len()));
            if let Some(&b) = halls.first() {
                return g.queue_train(b, kind, None).is_ok();
            }
        }
        false
    }

    /// Two workers per matter patch near a finished main building, plus three per
    /// working energy building.
    fn worker_target(&self, g: &Game) -> usize {
        let mut n = 0;
        for b in self.halls(g) {
            let c = g.building_center(g.building(b).unwrap());
            n += 2 * g.nodes.iter().filter(|nd| nd.resource == Resource::Matter && nd.remaining_milli > 0 && dist_to_rect(c, rect_px(nd.rect)) < 10 * TILE as i64).count();
        }
        (n + 3 * self.energy_buildings(g)).min(self.plan.max_workers)
    }

    fn energy_buildings(&self, g: &Game) -> usize {
        g.buildings.iter().filter(|b| b.owner == self.player && b.complete && self.live_energy(g, b)).count()
    }

    fn workers(&self, g: &Game) -> usize {
        self.ukind(g, self.plan.worker).map_or(0, |k| g.count_units(self.player, k))
    }

    /// Where to put a building.
    pub fn site(&mut self, g: &Game, intel: &Intel, kind: usize, site: Site) -> Option<(i32, i32)> {
        let p = self.player;
        let k = &g.building_kinds[kind];
        let (w, h) = (k.w, k.h);
        let halls: Vec<Pos> = self.halls(g).iter().map(|&b| g.building_center(g.building(b).unwrap())).collect();
        match site {
            Site::Expansion => {
                // The free spot nearest home, on this side of the map, with no enemy
                // building known nearby.
                let taken = |x: i32, y: i32| g.buildings.iter().any(|b| b.owner == p && b.x == x && b.y == y);
                let enemy_near = |c: Pos| {
                    intel.known.values().any(|kn| Pos::tile_center(kn.x, kn.y).dist(c) < 12 * TILE as i64) || intel.seen.iter().any(|s| s.pos.dist(c) < 8 * TILE as i64)
                };
                let mut spots: Vec<(i32, i32)> = g.base_spots().into_iter().chain(g.start_tile(p)).collect();
                spots.retain(|&(x, y)| {
                    let c = Pos::tile_center(x + 2, y + 1);
                    !taken(x, y) && g.can_place(p, kind, x, y) && !enemy_near(c) && c.dist(intel.home) <= c.dist(intel.enemy_home)
                });
                spots.sort_by_key(|&(x, y)| Pos::tile_center(x + 2, y + 1).dist(intel.home));
                spots.first().copied()
            }
            Site::Energy => g
                .nodes
                .iter()
                .filter(|n| n.resource == Resource::Energy && n.remaining_milli > 0 && g.can_place(p, kind, n.rect.0, n.rect.1))
                .map(|n| (halls.iter().map(|hp| dist_to_rect(*hp, rect_px(n.rect))).min().unwrap_or(i64::MAX), n))
                .filter(|(d, _)| *d < 24 * TILE as i64)
                .min_by_key(|(d, n)| (*d, n.rect.0, n.rect.1))
                .map(|(_, n)| (n.rect.0, n.rect.1)),
            Site::Main | Site::Defense => {
                // Spiral outward from a centre: the oldest main building, or, for
                // defenses, a point in front of the base nearest the enemy.
                let mut centres: Vec<(i32, i32)> = Vec::new();
                if site == Site::Defense
                    && let Some(front) = halls.iter().min_by_key(|c| c.dist(intel.enemy_home))
                {
                    let d = front.dist(intel.enemy_home).max(1);
                    let step = 5 * TILE as i64;
                    let p = Pos::new(front.x + ((intel.enemy_home.x - front.x) as i64 * step / d) as i32, front.y + ((intel.enemy_home.y - front.y) as i64 * step / d) as i32);
                    centres.push(p.tile());
                }
                for b in g.buildings.iter().filter(|b| b.owner == p && self.halls(g).contains(&b.id)) {
                    centres.push((b.x + 2, b.y + 1));
                }
                if centres.is_empty() {
                    centres.push(intel.home.tile());
                }
                let first = if site == Site::Defense { 0 } else { 3 };
                for (cx, cy) in centres {
                    for r in first..18i32 {
                        // Start each ring at a different corner, so buildings don't
                        // all line up on one side.
                        let turn = self.rng.below(4) as i32;
                        let mut best = None;
                        for dy in -r..=r {
                            for dx in -r..=r {
                                if dx.abs() != r && dy.abs() != r {
                                    continue;
                                }
                                let (dx, dy) = match turn {
                                    0 => (dx, dy),
                                    1 => (-dx, dy),
                                    2 => (dx, -dy),
                                    _ => (-dx, -dy),
                                };
                                let (x, y) = (cx + dx - w / 2, cy + dy - h / 2);
                                if best.is_none() && g.can_place(p, kind, x, y) && clear_around(g, x, y, w, h) && same_level(g, (cx, cy), (x, y)) {
                                    best = Some((x, y));
                                }
                            }
                        }
                        if best.is_some() {
                            return best;
                        }
                    }
                }
                None
            }
        }
    }

    /// One round of decisions. Call it every tick; it acts twice a second.
    pub fn act(&mut self, g: &mut Game, intel: &Intel) {
        if !(g.world.tick + self.player as u64 * 5).is_multiple_of(12) {
            return;
        }
        let p = self.player;
        let Some(worker_kind) = self.ukind(g, self.plan.worker) else { return };
        let workers = self.workers(g);
        let secs = (g.world.tick / TICKS_PER_SECOND as u64) as u32;
        let threatened = intel.threat.is_some();

        // Steps that have come due.
        while let Some(step) = self.plan.steps.get(self.next_step).cloned() {
            let due = match step.at {
                At::Workers(n) => workers >= n,
                At::Time(t) => secs >= t,
            };
            if !due {
                break;
            }
            self.next_step += 1;
            if let Some(kind) = self.bkind(g, step.building) {
                self.want(kind, step.site);
            }
        }
        // The reaction to invisibility.
        if intel.seen_invisible && !self.reacted {
            self.reacted = true;
            for (name, count) in self.plan.detection.clone() {
                let Some(kind) = self.bkind(g, name) else { continue };
                let n = match count {
                    Count::One => 1usize.saturating_sub(self.have(g, kind) + self.pending(g, kind) + self.todo.iter().filter(|t| t.0 == kind).count()),
                    Count::PerBase => self.halls(g).len().max(1),
                };
                for _ in 0..n {
                    self.want(kind, if count == Count::One { Site::Main } else { Site::Defense });
                }
            }
        }
        // Buildings that were called for and are gone (destroyed, or their builder
        // was killed on the way) go back on the list.
        for kind in 0..self.wanted.len() {
            let (n, site) = self.wanted[kind];
            if n == 0 {
                continue;
            }
            let listed = self.todo.iter().filter(|t| t.0 == kind).count();
            let missing = n.saturating_sub(self.have(g, kind) + self.pending(g, kind) + listed);
            for _ in 0..missing {
                // A main building lost comes first.
                if g.building_kinds[kind].trains.contains(&worker_kind) {
                    self.todo.push_front((kind, Site::Expansion));
                } else {
                    self.todo.push_back((kind, site));
                }
            }
        }

        // The next building: save up for it rather than spending on anything else.
        let mut saving = false;
        if let Some(&(kind, site)) = self.todo.front() {
            let cost = g.building_kinds[kind].cost;
            match g.check_build(p, kind) {
                // Its prerequisite isn't up yet, or there's no worker: wait, without
                // holding everything else up.
                Err(Refusal::Missing(_)) | Err(Refusal::NoBuilder) => {
                    // Let something behind it go first, if it can.
                    if self.todo.len() > 1 {
                        self.todo.rotate_left(1);
                    }
                }
                Err(_) => {
                    // Short of money. If it's only energy that's short, there's no
                    // use saving matter for it: carry on, and try something else.
                    let r = g.promised(p);
                    if g.player(p).matter() >= (cost.matter + r.matter) as u64 {
                        if self.todo.len() > 1 {
                            self.todo.rotate_left(1);
                        }
                    } else {
                        saving = true;
                    }
                }
                Ok(_) => match self.site(g, intel, kind, site) {
                    None => {
                        // Nowhere to put it: drop it.
                        self.todo.pop_front();
                        self.wanted[kind].0 = self.wanted[kind].0.saturating_sub(1);
                    }
                    Some(_) if !self.afford(g, cost) => saving = true,
                    Some((x, y)) => {
                        if g.order_build(p, kind, x, y).is_ok() {
                            self.todo.pop_front();
                        }
                    }
                },
            }
        }
        // Under attack, or with the enemy's army seen to be the stronger, the army
        // comes before buildings.
        let mine: i64 = g.world.units.iter().filter(|u| u.owner == p && g.units[u.kind].gather.is_empty()).map(|u| intel.unit_power(g, u.id)).sum();
        let danger = threatened || intel.enemy_power > mine;
        if danger {
            saving = false;
        }
        // And, for a side that has them, buildings that shoot: one more whenever the
        // enemy's army is well ahead, up to the plan's limit.
        if let Some((name, most)) = self.plan.defense
            && intel.enemy_power * 10 > mine * 12
            && let Some(kind) = self.bkind(g, name)
            && self.have(g, kind) + self.pending(g, kind) + self.todo.iter().filter(|t| t.0 == kind).count() < most
            && g.check_build(p, kind).is_ok()
        {
            self.wanted[kind] = (self.wanted[kind].0 + 1, Site::Defense);
            self.todo.push_front((kind, Site::Defense));
        }

        // Supply ahead: about one round of production spare.
        let pl = g.player(p);
        let cap = pl.supply_cap2;
        let committed = pl.supply_used2 + self.supply_queued(g);
        let max2 = (g.rules.max_supply * 2.0) as u32;
        let halls = self.halls(g);
        let makers = g.buildings.iter().filter(|b| b.owner == p && b.complete && !g.building_kinds[b.kind].trains.is_empty()).count() as u32;
        let spare_wanted = 2 * (2 + 2 * makers);
        if cap < max2 && committed + spare_wanted > cap + self.supply_coming(g) && !self.add_supply(g, intel) {
            saving = true;
        }

        // Workers.
        let want_workers = self.worker_target(g);
        let fast = workers < self.plan.fast_workers && !danger;
        if !saving && workers < want_workers {
            for &b in &halls {
                let Some(bd) = g.building(b) else { continue };
                let slots = g.building_kinds[bd.kind].slots as usize;
                let making = bd.queue.iter().chain(bd.active.iter().map(|a| &a.job)).filter(|j| matches!(j, Job::Train { kind, .. } if *kind == worker_kind)).count();
                if bd.queue.len() + bd.active.len() >= slots || (!fast && making >= 1) {
                    continue;
                }
                let pl = g.player(p);
                if pl.supply_used2 + self.supply_queued(g) + g.units[worker_kind].supply2 > pl.supply_cap2 || !self.afford(g, g.units[worker_kind].cost) {
                    break;
                }
                let job = if self.energy_short(g) > 0 { Resource::Energy } else { Resource::Matter };
                let _ = g.queue_train(b, worker_kind, Some(job));
            }
        }

        // Research, in the plan's order, in buildings that aren't busy.
        if !saving && !threatened {
            self.research(g);
        }

        // The army.
        if !saving && !(fast && self.plan.fast_workers > 0 && halls.len() == 1 && self.only_halls_train(g)) {
            self.train_army(g, workers < want_workers && !threatened, worker_kind);
        }
        if !saving {
            self.morph(g);
        }

        // More production when money piles up.
        if !saving && self.todo.is_empty() {
            let matter = g.player(p).matter();
            for (name, most) in self.plan.scale.clone() {
                let Some(kind) = self.bkind(g, name) else { continue };
                let have = self.have(g, kind) + self.pending(g, kind);
                let all_busy = g.buildings.iter().filter(|b| b.owner == p && b.kind == kind).all(|b| b.complete && !b.active.is_empty());
                if have < most && all_busy && matter >= 150 + g.building_kinds[kind].cost.matter as u64 && g.check_build(p, kind).is_ok() {
                    self.want(kind, Site::Main);
                    break;
                }
            }
        }

        self.staff_energy(g);
    }

    /// Whether this faction's army comes from its main buildings alone (Zerg).
    fn only_halls_train(&self, g: &Game) -> bool {
        let halls = self.halls(g);
        !g.buildings.iter().any(|b| b.owner == self.player && b.complete && !g.building_kinds[b.kind].trains.is_empty() && !halls.contains(&b.id))
    }

    fn research(&mut self, g: &mut Game) {
        let p = self.player;
        for id in self.plan.research.clone() {
            let found = g.buildings.iter().find(|b| {
                b.owner == p && b.complete && b.active.is_empty() && b.queue.is_empty() && g.building_kinds[b.kind].research.iter().any(|r| r.id == id)
            });
            let Some(b) = found else { continue };
            // A building that also trains units only researches if there's another
            // like it to carry on training.
            let k = &g.building_kinds[b.kind];
            if !k.trains.is_empty() && g.buildings.iter().filter(|o| o.owner == p && o.kind == b.kind && o.complete).count() < 2 {
                continue;
            }
            let bid = b.id;
            match g.check_research(bid, id) {
                Ok((_, _, cost)) if self.afford(g, cost) => {
                    let _ = g.queue_research(bid, id);
                    return;
                }
                _ => {}
            }
        }
    }

    /// Trains the army in the plan's proportions: each free production slot takes
    /// the unit furthest below its share that the building can make now.
    ///
    /// With `keep_worker_slot`, a main building with several slots keeps one for a
    /// worker, so the army doesn't crowd the economy out.
    fn train_army(&mut self, g: &mut Game, keep_worker_slot: bool, worker_kind: usize) {
        let p = self.player;
        let shares: Vec<(usize, u32)> = self.plan.army.iter().filter_map(|(id, s)| self.ukind(g, id).map(|k| (k, *s))).collect();
        if shares.is_empty() {
            return;
        }
        let total_share: u32 = shares.iter().map(|s| s.1).sum();
        let builders: Vec<u32> = g.buildings.iter().filter(|b| b.owner == p && b.complete && !g.building_kinds[b.kind].trains.is_empty()).map(|b| b.id).collect();
        for b in builders {
            loop {
                let bd = g.building(b).unwrap();
                let k = &g.building_kinds[bd.kind];
                let mut slots = k.slots as usize;
                let making_worker = bd.queue.iter().chain(bd.active.iter().map(|a| &a.job)).any(|j| matches!(j, Job::Train { kind, .. } if *kind == worker_kind));
                if keep_worker_slot && slots > 1 && k.trains.contains(&worker_kind) && !making_worker {
                    slots -= 1;
                }
                if bd.queue.len() + bd.active.len() >= slots {
                    break;
                }
                // Counts by supply, so a Zergling (half a supply) and a Hydralisk compare fairly.
                let have: Vec<u32> = shares.iter().map(|(k, _)| g.count_units(p, *k) as u32 * g.units[*k].supply2.max(1)).collect();
                let total: u32 = have.iter().sum::<u32>().max(1);
                let pl = g.player(p);
                let room = pl.supply_cap2.saturating_sub(pl.supply_used2 + self.supply_queued(g));
                // The units this building could make now, furthest below their share first.
                let mut order: Vec<(i64, usize)> = Vec::new();
                for (i, (k, share)) in shares.iter().enumerate() {
                    let trainable = matches!(g.check_train(b, *k), Ok(_) | Err(Refusal::CantAfford));
                    if g.units[*k].supply2 > room || !trainable {
                        continue;
                    }
                    order.push((have[i] as i64 * total_share as i64 - *share as i64 * total as i64, *k));
                }
                order.sort();
                // Take the first that can be paid for. One that's short of matter is
                // waited for, so cheap units don't starve dear ones; one that's short
                // only of energy is passed over.
                let mut pick = None;
                for (_, k) in order {
                    let cost = g.units[k].cost;
                    if self.afford(g, cost) {
                        pick = Some(k);
                        break;
                    }
                    let r = g.promised(p);
                    if g.player(p).matter() < (cost.matter + r.matter) as u64 {
                        break;
                    }
                }
                let Some(k) = pick else { break };
                if g.queue_train(b, k, None).is_err() {
                    break;
                }
            }
        }
    }

    /// Turns some units into others, as the plan says.
    fn morph(&mut self, g: &mut Game) {
        let p = self.player;
        for (from, into, tenths) in self.plan.morphs.clone() {
            let (Some(fk), Some(ik)) = (self.ukind(g, from), self.ukind(g, into)) else { continue };
            let froms: Vec<u32> = g.world.units.iter().filter(|u| u.owner == p && u.kind == fk && g.fighter(u.id).is_some_and(|f| f.morph.is_none())).map(|u| u.id).collect();
            let morphing = g.world.units.iter().filter(|u| u.owner == p && g.fighter(u.id).is_some_and(|f| f.morph.is_some_and(|m| m.0 == ik))).count();
            // Its other forms count too (a burrowed Lurker is a Lurker).
            let intos = g.world.units.iter().filter(|u| u.owner == p && (u.kind == ik || crate::tactics::forms(g, ik).contains(&u.kind))).count() + morphing;
            let all = froms.len() + intos;
            if all < 4 || intos as u32 * 10 >= all as u32 * tenths || !self.afford(g, g.units[ik].cost) {
                continue;
            }
            // The one nearest home, so it isn't caught changing in a fight.
            let home = g.start_tile(p).map(|(x, y)| Pos::tile_center(x, y)).unwrap_or(Pos::new(0, 0));
            if let Some(&id) = froms.iter().min_by_key(|&&id| g.world.unit(id).unwrap().pos.dist(home)) {
                let _ = g.transform(id, into);
            }
        }
    }

    /// How many more workers the energy buildings want.
    fn energy_short(&self, g: &Game) -> usize {
        if self.energy_glut {
            return 0;
        }
        let on = g.jobs.iter().filter(|(id, r)| **r == Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == self.player)).count();
        (3 * self.energy_buildings(g)).saturating_sub(on)
    }

    /// Three workers on each working energy building, and the rest on matter.
    fn staff_energy(&mut self, g: &mut Game) {
        let p = self.player;
        let on: Vec<u32> = g.jobs.iter().filter(|(id, r)| **r == Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == p)).map(|(id, _)| *id).collect();
        // When energy has piled up far beyond matter, the energy workers gather matter
        // until it's wanted again.
        let pl = g.player(p);
        if pl.energy() >= 400 && pl.matter() * 3 < pl.energy() {
            self.energy_glut = true;
        } else if pl.energy() < 150 {
            self.energy_glut = false;
        }
        let want = if self.energy_glut { 0 } else { 3 * self.energy_buildings(g) };
        if on.len() > want {
            for &id in on.iter().skip(want) {
                g.set_job(id, Resource::Matter);
            }
        } else if on.len() < want {
            let mut short = want - on.len();
            let ids: Vec<u32> = g.jobs.iter().filter(|(_, r)| **r == Resource::Matter).map(|(id, _)| *id).collect();
            for id in ids {
                if short == 0 {
                    break;
                }
                let can = g.world.unit(id).is_some_and(|u| u.owner == p && g.units[u.kind].gather.iter().any(|s| s.resource == Resource::Energy));
                if can && matches!(g.tasks.get(&id), Some(Task::Gather { .. }) | Some(Task::Idle)) {
                    g.set_job(id, Resource::Energy);
                    short -= 1;
                }
            }
        }
    }
}

/// Whether two tiles are at the same height, so a building isn't put down a cliff
/// from the base it belongs to.
fn same_level(g: &Game, a: (i32, i32), b: (i32, i32)) -> bool {
    let w = g.world.map.width() as i32;
    let h = g.world.map.height() as i32;
    let at = |(x, y): (i32, i32)| g.heights[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    at(a) == at(b)
}
