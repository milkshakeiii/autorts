//! The rush: a script, not a bot. It puts up what its simplest fighter needs with
//! a handful of workers, makes nothing but that, and from two minutes in sends everything it has
//! at the enemy every ten seconds. It chooses nothing and runs none of its units in a fight.
//!
//! It's here to ask one thing of the game and the bot: what comes of being rushed. And it's the
//! enemy of one level of the campaign, "The rusher". (The bot wins
//! 63 to 65% of them, which Henry finds about right: a rush should be possible, and not the best
//! thing to do. It's for the game's numbers to move that, never for the bot to be tuned to it.)

use autorts_sim::combat::Order;

use super::*;

/// How many workers put its first buildings up, and the most it makes (or two to a patch).
const FIRST_WORKERS: usize = 6;
const MOST_WORKERS: usize = 9;
/// How many places it makes its fighters in, once there's money for more than one; and how much
/// there has to be beside what another costs.
const PLACES: usize = 3;
const SPARE: u32 = 150;
/// The first attack, in seconds, and how many more it may be put off by; and how often after it.
const FIRST_ATTACK: u64 = 115;
const GIVE_OR_TAKE: u64 = 11;
const EVERY: u64 = 10;

/// What a rush is made of: the fighter that takes the least to unlock.
#[derive(Clone, Debug)]
pub struct Opening {
    pub unit: usize,
    /// The building that trains it, and what has to be built before it can be.
    pub producer: usize,
    pub tech: Vec<usize>,
}

#[derive(Clone)]
pub struct Rush {
    /// Finds places, counts what there is and knows what can be paid for.
    hands: Builder,
    opening: Option<Opening>,
    started: bool,
    next_attack: u64,
}

impl Rush {
    pub fn new(g: &Game, player: u8, seed: u64) -> Rush {
        let mut rng = Rng::new(seed);
        let faction = g.player(player).faction;
        let next_attack = (FIRST_ATTACK + rng.below(GIVE_OR_TAKE)) * TICKS_PER_SECOND as u64;
        // (With no army in its plan there's nothing for it to choose.)
        let plan = Plan { army: Vec::new(), ..crate::planner::plan(g, faction) };
        let hands = Builder::new(g, player, plan, rng.next_u64());
        Rush { hands, opening: crate::planner::opening(g, faction), started: false, next_attack }
    }

    /// Which player's ticks it thinks on (`Bot::think_on`).
    pub fn think_on(&mut self, turn: u8) {
        self.hands.turn = turn;
    }

    /// One round. Call it every tick: it builds twice a second.
    pub fn act(&mut self, g: &mut Game, intel: &mut Intel) {
        if let Some(opening) = self.opening.clone()
            && (g.world.tick + self.hands.turn as u64 * 5).is_multiple_of(12)
        {
            self.build(g, intel, &opening);
        }
        if g.world.tick >= self.next_attack {
            self.next_attack = g.world.tick + EVERY * TICKS_PER_SECOND as u64;
            self.attack(g, intel);
        }
    }

    fn build(&mut self, g: &mut Game, intel: &Intel, opening: &Opening) {
        let p = self.hands.player;
        let workers = self.hands.workers(g);
        if !self.started && workers >= FIRST_WORKERS {
            self.started = true;
            for &b in &opening.tech {
                self.hands.want(b, Site::Main);
            }
        }
        self.hands.replace_lost(g);
        // The next building: everything's saved for it, unless there's an enemy to fight.
        let mine: i64 = g.world.units.iter().filter(|u| u.owner == p && g.units[u.kind].gather.is_empty()).map(|u| intel.unit_power(g, u.id)).sum();
        let danger = intel.threat.is_some() || intel.enemy_power > mine;
        let mut saving = self.put_up_next(g, intel) && !danger;
        // Supply, a round of everything it makes things in ahead.
        let makers = g.buildings.iter().filter(|b| b.owner == p && b.complete && !g.building_kinds[b.kind].trains.is_empty()).count() as u32;
        let pl = g.player(p);
        let wanted = pl.supply_used2 + self.hands.supply_queued(g) + 2 * (2 + 2 * makers);
        if (self.hands.plan.supply_building.is_some() || self.hands.plan.supply_unit.is_some()) && pl.supply_cap2 < (g.rules.max_supply * 2.0) as u32 && wanted > pl.supply_cap2 + self.hands.supply_coming(g, u32::MAX) && !self.add_supply(g, intel) {
            saving = true;
        }
        if saving {
            return;
        }
        let want = (2 * self.patches(g)).min(MOST_WORKERS);
        self.make_workers(g, workers, want);
        self.make_fighters(g, opening.unit, workers < want && intel.threat.is_none());
        // Another place to make them. (Not where that's the main building: it has more to it.)
        let k = &g.building_kinds[opening.producer];
        let busy = g.buildings.iter().filter(|b| b.owner == p && b.kind == opening.producer).all(|b| b.complete && !b.active.is_empty());
        if Some(opening.producer) != self.hands.plan.hall
            && self.hands.todo.is_empty()
            && self.hands.have(g, opening.producer) + self.hands.pending(g, opening.producer) < PLACES
            && busy
            && g.player(p).matter() >= (SPARE + k.cost.matter) as u64
            && g.check_build(p, opening.producer).is_ok()
        {
            self.hands.want(opening.producer, Site::Main);
        }
    }

    /// Orders the first building on the list, or lets the one behind it go first if it can't go
    /// up yet for want of something else. Whether it's matter it's waiting for.
    fn put_up_next(&mut self, g: &mut Game, intel: &Intel) -> bool {
        let p = self.hands.player;
        let Some(&(kind, site)) = self.hands.todo.front() else { return false };
        let cost = g.building_kinds[kind].cost;
        let short = g.player(p).matter() < (cost.matter + g.promised(p).matter) as u64;
        let allowed = g.check_build(p, kind);
        if g.building_kinds[kind].upgraded_from.is_some() && allowed == Err(Refusal::NoBuilder) {
            match self.hands.upgrade_site(g, kind) {
                Some((b, Ok(_))) if self.hands.afford(g, cost) => {
                    if g.queue_upgrade(b, kind).is_ok() {
                        self.hands.todo.pop_front();
                    }
                    return false;
                }
                Some((_, Ok(_) | Err(Refusal::CantAfford))) if short => return true,
                _ => {}
            }
        } else if !matches!(allowed, Err(Refusal::Missing(_) | Refusal::NoBuilder)) {
            if short {
                return true;
            }
            if self.hands.afford(g, cost) {
                self.hands.todo.pop_front();
                match self.hands.site(g, intel, kind, site) {
                    // (Nowhere to put it: that's that.)
                    None => self.hands.wanted[kind].0 = self.hands.wanted[kind].0.saturating_sub(1),
                    Some((x, y)) if g.order_build(p, kind, x, y).is_err() => self.hands.todo.push_front((kind, site)),
                    Some(_) => {}
                }
                return false;
            }
        }
        self.hands.todo.rotate_left(1);
        false
    }

    /// Orders more supply: a building if there's one that gives it, or else a unit. Whether it
    /// managed to.
    fn add_supply(&mut self, g: &mut Game, intel: &Intel) -> bool {
        let p = self.hands.player;
        if let Some(kind) = self.hands.plan.supply_building
            && self.hands.afford(g, g.building_kinds[kind].cost)
            && let Some((x, y)) = self.hands.site(g, intel, kind, Site::Main)
        {
            return g.order_build(p, kind, x, y).is_ok();
        }
        if let Some(kind) = self.hands.plan.supply_unit
            && self.hands.afford(g, g.units[kind].cost)
        {
            let load = |b: &u32| g.building(*b).map_or(usize::MAX, |b| b.queue.len() + b.active.len());
            return self.hands.halls(g).into_iter().min_by_key(load).is_some_and(|b| g.queue_train(b, kind, None).is_ok());
        }
        false
    }

    /// How many patches of matter there are by its finished main buildings.
    fn patches(&self, g: &Game) -> usize {
        let near = |b: &u32| {
            let c = g.building_center(g.building(*b).unwrap());
            g.nodes.iter().filter(|n| n.resource == Resource::Matter && n.remaining_milli > 0 && dist_to_rect(c, rect_px(n.rect)) < 10 * TILE as i64).count()
        };
        self.hands.halls(g).iter().map(near).sum()
    }

    /// One worker at a time from each main building.
    fn make_workers(&self, g: &mut Game, workers: usize, want: usize) {
        let worker = self.hands.plan.worker;
        if workers >= want {
            return;
        }
        for b in self.hands.halls(g) {
            let Some(bd) = g.building(b) else { continue };
            let making = bd.queue.iter().chain(bd.active.iter().map(|a| &a.job)).any(|j| matches!(j, Job::Train { kind, .. } if *kind == worker));
            if making || bd.queue.len() + bd.active.len() >= g.building_kinds[bd.kind].slots as usize {
                continue;
            }
            if !self.fits(g, worker) || !self.hands.afford(g, g.units[worker].cost) {
                return;
            }
            let _ = g.queue_train(b, worker, Some(Resource::Matter));
        }
    }

    /// Its fighter, in every free place there is: but for one in a main building with several, if
    /// that's to be a worker's.
    fn make_fighters(&self, g: &mut Game, unit: usize, keep_worker_slot: bool) {
        let p = self.hands.player;
        let worker = self.hands.plan.worker;
        let places: Vec<u32> = g.buildings.iter().filter(|b| b.owner == p && b.complete && g.building_kinds[b.kind].trains.contains(&unit)).map(|b| b.id).collect();
        for b in places {
            loop {
                let bd = g.building(b).unwrap();
                let k = &g.building_kinds[bd.kind];
                let making_worker = bd.queue.iter().chain(bd.active.iter().map(|a| &a.job)).any(|j| matches!(j, Job::Train { kind, .. } if *kind == worker));
                let kept = keep_worker_slot && k.slots > 1 && k.trains.contains(&worker) && !making_worker;
                if bd.queue.len() + bd.active.len() + kept as usize >= k.slots as usize || !self.fits(g, unit) || !self.hands.afford(g, g.units[unit].cost) || g.queue_train(b, unit, None).is_err() {
                    break;
                }
            }
        }
    }

    /// Whether there's the supply for one more of a unit.
    fn fits(&self, g: &Game, unit: usize) -> bool {
        let pl = g.player(self.hands.player);
        pl.supply_used2 + self.hands.supply_queued(g) + g.units[unit].supply2 <= pl.supply_cap2
    }

    /// Sends every fighter that's standing about at the enemy.
    fn attack(&self, g: &mut Game, intel: &mut Intel) {
        let me = self.hands.player;
        let ids: Vec<u32> = g
            .world
            .units
            .iter()
            .filter(|u| u.owner == me && !u.hidden && g.units[u.kind].gather.is_empty() && !g.combat_kinds[u.kind].attacks.is_empty())
            .filter(|u| g.fighter(u.id).is_some_and(|f| f.order == Order::Idle))
            .map(|u| u.id)
            .collect();
        if let Some(first) = ids.first() {
            let to = intel.attack_target(g, g.world.unit(*first).unwrap().pos);
            g.order_attack_move(&ids, to);
        }
    }
}
