//! Bot v4's way of running an economy (level 4).
//!
//! Bots v0 to v3 put their buildings up on a timetable of worker counts, with
//! fixed numbers of workers to a patch and to an energy building. The numbers
//! suit Brood War's prices and its workers, and a team made on the
//! army-building screen needn't be anything like either (Henry, 2026-12-11:
//! "The AI should be powerful regardless of what units and buildings it's
//! controlling"). So nothing here is a number about a faction. It goes by
//! what the faction's own data says and by what's in the bank:
//!
//! - **Workers** never stop, up to as many as the nodes in reach keep busy.
//!   How many that is comes from how the worker gathers: one that takes it
//!   straight from the node, as many as the node allows; one that carries
//!   loads back, as many as fit in the time a round trip takes.
//! - **Supply** is bought ahead of need from whatever gives the most for its
//!   cost (a building, a unit, or main buildings if there's nothing else),
//!   by how fast what's being made will use it up.
//! - **How big an army** is the tactical layer's to say: it tries the
//!   enemy's whole army, as far as that's known, against this side's at home
//!   (`Tactics::safety`), and while that fight would be lost the side is
//!   `exposed`. Three ways of spending follow from it:
//!   - *safe* (not exposed): the economy first. Workers, then the buildings
//!     on the list in order, then research (kept back for, once the units
//!     it improves have cost several times as much), and the army gets
//!     what's left. (While the next of those can't be paid for yet nothing
//!     is left, so they're saved for one after another.)
//!   - *army first* (exposed, and no further behind in workers and bases than
//!     the enemy's seen to be; or the enemy's army is on its way): the army's
//!     units and the buildings that make them, and the rest out of what's
//!     over.
//!   - *both* (exposed, and behind in workers or bases too): making nothing
//!     but army from a smaller economy only loses more slowly. Workers go on,
//!     a base goes up to match the enemy's, and the army gets the rest.
//! - **Workers come before buildings**, but only take what they need: the
//!   cost of the next one, less what will have come in by the time there's a
//!   free slot for it. What's over goes down the list of buildings, each
//!   keeping back what it costs until it can be paid for.
//! - **The next building** goes on the list by what's short: something to
//!   make the army with, timed to be ready as the first base's workers run
//!   out of room (or at once, if the enemy's seen to have the like); energy,
//!   once something that can be made costs it; a new base, timed the same
//!   way; another place to make the army when what's coming in is more than
//!   the ones there are can spend; then the buildings the rest of the army
//!   needs and those for research, as the army grows.
//! - **As supply gets short** (bot v5, by degrees from a quarter of the most
//!   there can be; see `SCARCE_AT`) the army's chosen by what a unit's worth for
//!   its supply more than for its money, and from half way, with money to spare,
//!   that goes on places for the dear units, enough of them to make the army
//!   over again.
//! - **A unit that another turns into** is made by way of that one: its share
//!   of the army is trained as the first, and changed near home, once what it
//!   needs is up, while nothing's coming.

use autorts_sim::data::Deposit;

use super::*;

mod handed;

/// What bot v4's economy keeps between rounds.
#[derive(Clone, Debug, Default)]
pub struct V4 {
    /// How many workers the first base keeps busy: until there are that many,
    /// a main building with several slots makes nothing but workers.
    first_base: usize,
    /// Something that's wanted is waiting on energy alone.
    pub energy_wanted: bool,
    /// How many fewer workers are kept on energy than the army's units call
    /// for, because it's piled up; and how much there was two seconds ago.
    energy_trim: usize,
    energy_before: u64,
    /// Rounds in a row the front of the list has waited on energy alone.
    energy_waits: u32,
    /// What the tactical layer says of the army: whether the enemy's would
    /// come off the better against it at home, whether the enemy's is on its
    /// way, and what the enemy's is reckoned to be worth.
    pub exposed: bool,
    pub incoming: bool,
    pub reckoned: u32,
    /// The army has something to answer at home (from level 5: see `tactics::parties`). A lone
    /// scout, or a party a few guards see to, isn't that.
    pub at_home: bool,
    /// Supply's what's short, and there's money to spare (level 5).
    rich: bool,

    /// The matter gathered so far (in thousandths), at each round of the last
    /// twenty seconds: what's coming in is read off it.
    gathered: VecDeque<(u64, u64)>,
}

impl V4 {
    /// Matter coming in, in thousandths a tick, over the last twenty seconds.
    fn income(&self) -> u64 {
        match (self.gathered.front(), self.gathered.back()) {
            (Some(&(t0, g0)), Some(&(t1, g1))) if t1 > t0 => (g1 - g0) / (t1 - t0),
            _ => 0,
        }
    }
}

fn total(c: Cost) -> u32 {
    c.matter + c.energy
}

/// A building that opens up more of the army goes up at once if it costs no
/// more than this many seconds of what's coming in.
const TECH_SECONDS: u64 = 12;
/// The same for bot v5.
const TECH_SECONDS_V5: u64 = 36;

/// Supply, not money, is what's short from this share of the most supply there can be (in
/// hundredths): the army's chosen by what a unit's worth for its supply.
const SHORT_AT: u32 = 75;
/// For bot v5 it gets short by degrees: from here it counts for a third, and from half way for
/// two thirds. A card's price goes by what it's worth, so money buys as much of a common as of
/// a rare, but the rare takes half the supply: at minute ten a third of the sides are at the
/// limit, and three fifths of a v4 army there was commons.
/// (Going wholly by supply from here on, bot v5 won 1 match of 36 against v5 before it with
/// three of `data/teams`, whose dear units aren't worth their money: Legion, Gleaners and
/// Reapers. By degrees it's 12 of 36. In drafted decks, with this, `TECH_SECONDS_V5` and the
/// rules below, bot v5 scored 57.4 +-2.1% against v5 before them over 112 pairs, and 22% of its
/// army was rares where 16% had been, the first of them 50 seconds sooner. With supply not
/// counted short till `SHORT_AT` it was 52.1 +-2.7% over 84 of those. 2026-12-22.)
const SCARCE_AT: u32 = 25;
/// From this share of it, with this many seconds of what comes in to spare, the spare goes on
/// places for the units that are worth the most for their supply, till those could spend what's
/// in the bank in `REMAKE_SECONDS`: an army that's lost at the limit is then made again at once.
/// (It doesn't get it off the limit. In minutes nine to twelve, with the enemy's army still over
/// a quarter of its own, bot v5 was there 10% of the time against bot v4 where it had been 14%,
/// but 18% against v5 before these rules, which was there 11%: 28 pairs each, 2026-12-22. Only
/// an attack takes an army off it.)
const DEAR_AT: u32 = 50;
const SPARE_SECONDS: u64 = 6;
const REMAKE_SECONDS: u32 = 45;
/// And from this share of it, with that many seconds' income in the bank, no more workers:
/// but only with half as many as its bases could use or more, so that a side whose workers have
/// been killed under a big army makes them again. (With next to nothing coming in, any bank at
/// all is twenty seconds of it.)
const WORKERS_DONE_AT: u32 = 75;
const WORKERS_DONE_SECONDS: u64 = 20;
/// With supply short and matter to spare, this many more workers on energy while there's less
/// than this much in the bank: it's what dear units and their buildings wait for.
const MORE_ON_ENERGY: usize = 4;
const ENERGY_LOW: u64 = 150;

/// Money's put by for a research once the units it improves have cost this
/// many times as much. In 56 matches of decks with research cards that won as
/// often as never putting any by (32 to 24 and 33 to 22), with more of it
/// researched; at twice the price it was 28 to 27, and at the price itself 12
/// to 15 of 28 (2026-12-21).
const SAVE_AT: u32 = 4;

/// A unit turns into another within this many tiles of a building of its side's, with no
/// enemy seen as near to it; and no more of the army at once than one in so many.
const CHANGES_WITHIN: i64 = 12;
const CHANGING_AT_ONCE: usize = 4;

/// Bot v5 puts up no more places to make the army while more than this share of
/// those there are (in hundredths) stand idle or aren't finished. Bot v4 went by
/// what they could spend against what comes in, and half of what comes in goes on
/// workers, supply and buildings: at seven minutes it had ten places and money
/// for five. In drafted decks bot v5 scored 58% against v5 without it (40 pairs)
/// and 58% against v4 (56 pairs), three points either way (2026-12-22).
const IDLE_PLACES: usize = 34;

/// Nor does it once those there are (and on their way) would make all the army there's supply
/// for in this many seconds, whatever's in the bank: at the supply limit there's always more in
/// the bank than an army costs, and it went on for as long as the match did. The most places a
/// side ever had, in 52 matches, came down from 62 to 24 (nine in ten sides had 34 or fewer, and
/// now 21), and the most main buildings from 35 to 24. A minute allowed 33. It scored 48.7
/// +-1.4% against going without (112 pairs), and 48.1 +-1.9% with the setup that trains in its
/// main buildings (40 pairs): no better, and a point or so worse if it's anything. (2026-12-22.)
const WHOLE_ARMY_SECONDS: u32 = 90;

impl Builder {
    /// The centres of this player's finished main buildings.
    fn hall_centres(&self, g: &Game) -> Vec<Pos> {
        self.halls(g).into_iter().filter_map(|b| g.building(b)).map(|b| g.building_center(b)).collect()
    }

    /// How many workers a node keeps busy. Taken straight from the node, as
    /// many as it allows at once. Carried back, one gathers at a time, so it's
    /// as many as fit in a round trip: the time at the node and the walk to
    /// the nearest main building and back, over the time at the node (two to
    /// a patch of matter and three to an energy building, for Brood War's).
    fn room(&self, g: &Game, node: usize, halls: &[Pos]) -> usize {
        let n = &g.nodes[node];
        let wk = self.plan.worker;
        let Some(spec) = g.units[wk].gather.iter().find(|s| s.resource == n.resource) else { return 0 };
        match spec.deposit {
            Deposit::Instant => spec.max_per_node.max(1) as usize,
            Deposit::CarryBack => {
                let (x, y, w, h) = n.rect;
                let c = Pos::new(x * TILE + w * TILE / 2, y * TILE + h * TILE / 2);
                let d = halls.iter().map(|hp| hp.dist(c)).min().unwrap_or(0);
                // (From the side of the building to the side of the node.)
                let walk = (d - 3 * TILE as i64).max(0);
                let speed = (g.world.kinds[wk].speed as i64).max(1);
                let (work, trip) = (spec.ticks.max(1) as i64, 2 * walk / speed);
                // (To the nearest whole worker: one more than a node keeps
                // busy adds little.)
                ((2 * (work + trip) + work) / (2 * work)).clamp(1, 4) as usize
            }
        }
    }

    /// The nodes of a resource this side can work now: matter near a finished
    /// main building; energy there too if the worker takes it straight from
    /// the node, or else wherever one of this side's finished energy buildings
    /// stands.
    fn workable(&self, g: &Game, r: Resource, halls: &[Pos]) -> Vec<usize> {
        let p = self.player;
        let wk = self.plan.worker;
        let Some(spec) = g.units[wk].gather.iter().find(|s| s.resource == r) else { return Vec::new() };
        (0..g.nodes.len())
            .filter(|&i| {
                let n = &g.nodes[i];
                if n.resource != r || n.remaining_milli == 0 {
                    return false;
                }
                if spec.inside {
                    n.building.and_then(|b| g.building(b)).is_some_and(|b| b.owner == p && b.complete)
                } else {
                    halls.iter().any(|&c| dist_to_rect(c, rect_px(n.rect)) < 10 * TILE as i64)
                }
            })
            .collect()
    }

    /// How many workers the nodes of a resource in reach keep busy.
    pub(super) fn rooms(&self, g: &Game, r: Resource) -> usize {
        let halls = self.hall_centres(g);
        self.workable(g, r, &halls).into_iter().map(|n| self.room(g, n, &halls)).sum()
    }

    /// The same for matter, counting the main buildings still going up: the
    /// workers for a new base are made while it's built, so they're there to
    /// work it the moment it's done.
    fn rooms_soon(&self, g: &Game) -> usize {
        let p = self.player;
        let wk = self.plan.worker;
        let halls: Vec<Pos> = g.buildings.iter().filter(|b| b.owner == p && g.building_kinds[b.kind].trains.contains(&wk) && !g.building_kinds[b.kind].dropoff.is_empty()).map(|b| g.building_center(b)).collect();
        self.workable(g, Resource::Matter, &halls).into_iter().map(|n| self.room(g, n, &halls)).sum()
    }

    /// Workers that aren't gathering: putting buildings up, or out scouting.
    /// (A few more are made to take their places.)
    fn workers_away(&self, g: &Game) -> usize {
        let p = self.player;
        let wk = self.plan.worker;
        g.world.units.iter().filter(|u| u.owner == p && u.kind == wk && !matches!(g.tasks.get(&u.id), Some(Task::Gather { .. }))).count().min(6)
    }

    /// Whether a unit can be made, or will be once what's going up is done:
    /// what it requires and a place to make it are there or on their way.
    fn coming_soon(&self, g: &Game, unit: usize) -> bool {
        let got = |b: usize| self.have(g, b) + self.pending(g, b) > 0;
        g.units[unit].requires.iter().all(|&r| got(r)) && (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&unit) && got(b))
    }

    /// The share of what the army costs that's energy, going by the shares of
    /// its units and the units that go with it: those that can be made, or
    /// soon will be. (Energy isn't gathered for units that are a long way
    /// off.)
    fn energy_share(&self, g: &Game) -> f64 {
        let (mut m, mut e) = (0.0, 0.0);
        let mut shares = 0.0;
        for &(k, s) in self.plan.army.iter().filter(|a| self.coming_soon(g, a.0)) {
            let (c, supply) = (g.units[k].cost, (g.units[k].supply2.max(1)) as f64 / 2.0);
            m += s as f64 * c.matter as f64 / supply;
            e += s as f64 * c.energy as f64 / supply;
            shares += s as f64;
        }
        let got = |b: usize| self.have(g, b) + self.pending(g, b) > 0;
        for &(_, into, s) in self.plan.changes.iter().filter(|c| g.units[c.1].requires.iter().all(|&r| got(r))) {
            let (c, supply) = (g.units[into].cost, (g.units[into].supply2.max(1)) as f64 / 2.0);
            m += s as f64 * c.matter as f64 / supply;
            e += s as f64 * c.energy as f64 / supply;
        }
        for &(k, per) in self.plan.support.iter().filter(|a| self.coming_soon(g, a.0)) {
            let c = g.units[k].cost;
            let n = shares / per.max(1) as f64;
            m += n * c.matter as f64;
            e += n * c.energy as f64;
        }
        if m + e <= 0.0 { 0.0 } else { e / (m + e) }
    }

    /// How many workers ought to be on energy, were there room for them all.
    fn energy_demand(&self, g: &Game) -> usize {
        // (Fewer while it's piled up: see `staff_energy4`.)
        let n = ((self.energy_share(g) * self.workers(g) as f64 * 1.15).ceil() as usize).saturating_sub(self.v4.energy_trim);
        // Something wanted costs energy and none is coming in: a few to start.
        let n = if self.v4.energy_wanted { n.max(2) } else { n };
        if self.v4.rich && g.spendable(self.player).1 < ENERGY_LOW && self.uses_energy(g) { n + MORE_ON_ENERGY } else { n }
    }

    /// Whether anything its faction has costs energy.
    fn uses_energy(&self, g: &Game) -> bool {
        let f = g.player(self.player).faction;
        g.units.iter().any(|u| u.faction == f && u.cost.energy > 0) || g.building_kinds.iter().any(|b| b.faction == f && (b.cost.energy > 0 || b.research.iter().any(|r| r.cost.energy + r.cost_per_level.energy > 0)))
    }

    /// How many workers to keep on energy: as many as are wanted and there's
    /// room for.
    fn energy_workers(&self, g: &Game) -> usize {
        self.energy_demand(g).min(self.rooms(g, Resource::Energy))
    }

    /// Workers wanted in all: as many as the matter in reach keeps busy (and
    /// will, once the bases going up are done), those on energy, and as many
    /// again as are away building or scouting.
    fn worker_target4(&self, g: &Game) -> usize {
        (self.rooms_soon(g) + self.energy_workers(g) + self.workers_away(g)).min(self.plan.max_workers)
    }

    /// Whether everything a building needs first is up.
    fn requirements_met(&self, g: &Game, kind: usize) -> bool {
        let p = self.player;
        g.building_kinds[kind].requires.iter().all(|&r| g.buildings.iter().any(|b| b.owner == p && b.complete && g.building_kinds[b.kind].counts_as.contains(&r)))
    }

    /// Whether some unit of this player's could put a building up.
    fn can_be_built(&self, g: &Game, kind: usize) -> bool {
        let faction = g.player(self.player).faction;
        (0..g.units.len()).any(|u| g.units[u].faction == faction && g.units[u].build.as_ref().is_some_and(|(_, ks)| ks.contains(&kind)))
    }

    /// Where more supply comes from: the building or unit that gives the most
    /// for its cost and can be had now. A main building only if nothing else
    /// gives any. (`true` for a unit.)
    fn supply_source(&self, g: &Game) -> Option<(bool, usize)> {
        let p = self.player;
        let faction = g.player(p).faction;
        let hall = self.plan.hall;
        let done = |kind: usize| g.buildings.iter().any(|b| b.owner == p && b.complete && g.building_kinds[b.kind].counts_as.contains(&kind));
        let mut offers: Vec<(u32, bool, usize)> = Vec::new();
        // (For a person's buildings, only a unit that one of them makes: to put a building up
        // is the person's to say.)
        let handed = self.only.is_some();
        for b in (0..g.building_kinds.len()).filter(|&b| g.building_kinds[b].faction == faction && !handed) {
            let k = &g.building_kinds[b];
            if k.supply_provided2 == 0 || Some(b) == hall || k.upgraded_from.is_some() || !self.can_be_built(g, b) || !self.requirements_met(g, b) {
                continue;
            }
            offers.push((total(k.cost) * 1000 / k.supply_provided2, false, b));
        }
        for u in (0..g.units.len()).filter(|&u| g.units[u].faction == faction) {
            let k = &g.units[u];
            if k.supply_provided2 == 0 || !k.requires.iter().all(|&r| done(r)) || !(0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&u) && done(b)) {
                continue;
            }
            if handed && !self.makeable(g, u) {
                continue;
            }
            offers.push((total(k.cost) * 1000 / k.supply_provided2, true, u));
        }
        if offers.is_empty()
            && !handed
            && let Some(h) = hall
            && g.building_kinds[h].supply_provided2 > 0
            && self.can_be_built(g, h)
        {
            offers.push((0, false, h));
        }
        let best = offers.into_iter().min();
        best.map(|(_, unit, kind)| (unit, kind))
    }

    /// Supply ahead of need: enough for what's being made to use up in the
    /// time more would take to arrive. What can't be paid for is set aside.
    fn supply4(&mut self, g: &mut Game, intel: &Intel) {
        let p = self.player;
        let max2 = (g.rules.max_supply * 2.0) as u32;
        let Some((unit, kind)) = self.supply_source(g) else { return };
        let (cost, gives, lead) = if unit {
            (g.units[kind].cost, g.units[kind].supply_provided2, g.units[kind].build_ticks)
        } else {
            (g.building_kinds[kind].cost, g.building_kinds[kind].supply_provided2, g.building_kinds[kind].build_ticks + 4 * TICKS_PER_SECOND)
        };
        // How fast supply goes: every place that makes units, making the
        // hungriest thing it might.
        let wk = self.plan.worker;
        let makes = |u: usize| u == wk || self.plan.army.iter().any(|a| a.0 == u) || self.plan.support.iter().any(|s| s.0 == u);
        let mut per_1000_ticks: u64 = 0;
        // (Bot v5 counts what's going up too, for as much of that time as it'll be there. It
        // stood 5 seconds a match at 36 supply of 36 as its first place for fighters was done.)
        for b in g.buildings.iter().filter(|b| b.owner == p && (b.complete || (self.level >= 5 && b.build_ticks_left < lead))) {
            let k = &g.building_kinds[b.kind];
            let there = if b.complete { lead } else { lead - b.build_ticks_left } as u64;
            let rate = k.trains.iter().filter(|&&u| makes(u)).map(|&u| g.units[u].supply2 as u64 * 1000 / g.units[u].build_ticks.max(1) as u64).max().unwrap_or(0);
            per_1000_ticks += rate * k.slots as u64 * there / lead.max(1) as u64;
        }
        // (And no faster than what's coming in pays for, in whichever of
        // workers and the army takes more supply for its cost.)
        let per_matter = |u: usize| g.units[u].supply2 as u64 * 1_000_000 / (total(g.units[u].cost).max(1) as u64);
        let hungriest = self.plan.army.iter().map(|a| a.0).chain([wk]).map(per_matter).max().unwrap_or(0);
        let paid_for = self.v4.income() * hungriest / 1_000_000;
        let ahead = (per_1000_ticks.min(paid_for) * lead as u64 / 1000) as u32 + 2;
        for _ in 0..3 {
            let pl = g.player(p);
            let cap = pl.supply_cap2;
            let committed = pl.supply_used2 + self.supply_queued(g);
            if cap >= max2 || committed + ahead <= cap + self.supply_coming4(g, lead) {
                return;
            }
            if !self.afford(g, cost) {
                self.set_aside(cost);
                return;
            }
            let ordered = if unit {
                let mut makers: Vec<u32> = g.buildings.iter().filter(|b| b.owner == p && b.complete && self.runs(b.id) && g.building_kinds[b.kind].trains.contains(&kind)).map(|b| b.id).collect();
                makers.sort_by_key(|&b| g.building(b).map_or(usize::MAX, |bd| bd.queue.len() + bd.active.len()));
                makers.first().is_some_and(|&b| g.queue_train(b, kind, None).is_ok())
            } else {
                let site = if Some(kind) == self.plan.hall { Site::Expansion } else { Site::Main };
                match self.site(g, intel, kind, site).or_else(|| self.site(g, intel, kind, Site::Main)) {
                    Some((x, y)) => g.order_build(p, kind, x, y).is_ok(),
                    None => false,
                }
            };
            if !ordered || gives == 0 {
                return;
            }
        }
    }

    /// Supply on its way that will be there within `ticks`: a building that
    /// takes longer than that to finish (a new base, say) is no help yet.
    fn supply_coming4(&self, g: &Game, ticks: u32) -> u32 {
        let p = self.player;
        let mut n = 0;
        for b in g.buildings.iter().filter(|b| b.owner == p) {
            if !b.complete && b.build_ticks_left <= ticks {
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
                && g.building_kinds[*kind].build_ticks <= ticks
            {
                n += g.building_kinds[*kind].supply_provided2;
            }
        }
        n
    }

    /// How many workers will be made in the next `ticks`, going by the main
    /// buildings there are and what's coming in.
    fn workers_during(&self, g: &Game, ticks: u32, fast: bool) -> usize {
        let wk = self.plan.worker;
        let slots: u32 = self.halls(g).iter().filter_map(|&b| g.building(b)).map(|b| if fast { g.building_kinds[b.kind].slots } else { 1 }).sum();
        let by_halls = (slots * ticks / g.units[wk].build_ticks.max(1)) as u64;
        let by_income = self.v4.income() * ticks as u64 / 1000 / (g.units[wk].cost.matter.max(1) as u64);
        by_halls.min(by_income) as usize
    }

    /// How far supply is what's short, and not money, in hundredths (see `SCARCE_AT`).
    pub(super) fn supply_short(&self, g: &Game) -> u32 {
        if self.supply_past(g, SHORT_AT) {
            100
        } else if self.level < 5 || !self.supply_past(g, SCARCE_AT) {
            0
        } else if self.supply_past(g, 50) {
            67
        } else {
            33
        }
    }

    /// Whether this side's come this far towards the most supply there can be, in hundredths
    /// of it.
    fn supply_past(&self, g: &Game, share: u32) -> bool {
        g.player(self.player).supply_used2 as f64 * 100.0 >= g.rules.max_supply * 2.0 * share as f64
    }

    /// Whether there's this many seconds of what comes in to spare in the bank.
    fn banked(&self, g: &Game, seconds: u64) -> bool {
        g.spendable(self.player).0 >= seconds * self.income_per_second() as u64
    }

    /// Of these units, the ones that are worth the most for their supply (no less than three
    /// quarters of what the best is), the best first.
    fn dear(&self, g: &Game, units: &[usize]) -> Vec<usize> {
        let mut by: Vec<(u32, usize)> = units.iter().map(|&u| (crate::planner::worth(g, u) * 100 / g.units[u].supply2.max(1), u)).collect();
        by.sort_by_key(|&(w, u)| (std::cmp::Reverse(w), u));
        let best = by.first().map_or(0, |b| b.0);
        by.into_iter().filter(|b| b.0 * 4 >= best * 3).map(|b| b.1).collect()
    }

    /// What could be added to the army in the next `ticks`: the fighters
    /// being made that will be done by then, and as many more of the army's
    /// units as the slots that are free (or come free) could turn out in that
    /// time, and the money there is and is coming in would pay for. For bot v5
    /// with all the supply there can be, it's as if supply were free: it's what
    /// could take the place of what's lost.
    pub fn potential(&self, g: &Game, ticks: u32) -> Vec<usize> {
        let full = self.level >= 5 && g.player(self.player).supply_cap2 as f64 >= g.rules.max_supply * 2.0;
        self.could_make(g, ticks, if full { u32::MAX } else { 0 })
    }

    /// The same with this much supply come free (in halves).
    fn could_make(&self, g: &Game, ticks: u32, freed: u32) -> Vec<usize> {
        let p = self.player;
        let mut out = Vec::new();
        let (bank, mut energy) = g.spendable(p);
        let mut matter = bank + self.v4.income() * ticks as u64 / 1000;
        let pl = g.player(p);
        let mut room = pl.supply_cap2.saturating_sub(pl.supply_used2 + self.supply_queued(g)).saturating_add(freed);
        let fights = |u: usize| g.units[u].gather.is_empty() && crate::intel::fights(g, u);
        let mut order: Vec<(usize, u32)> = self.plan.army.clone();
        order.sort_by_key(|a| (std::cmp::Reverse(a.1), a.0));
        for b in g.buildings.iter().filter(|b| b.owner == p && b.complete) {
            let k = &g.building_kinds[b.kind];
            if k.trains.is_empty() {
                continue;
            }
            // When each slot comes free.
            let mut free_at: Vec<u32> = Vec::new();
            for a in &b.active {
                if let Job::Train { kind, .. } = a.job
                    && a.ticks_left <= ticks
                    && fights(kind)
                {
                    out.push(kind);
                }
                free_at.push(a.ticks_left.min(ticks));
            }
            free_at.resize((k.slots as usize).max(free_at.len()), 0);
            free_at.sort();
            // (What's waiting its turn takes the first of them.)
            let waiting = b.queue.len().min(free_at.len());
            free_at.drain(..waiting);
            let Some(&(u, _)) = order.iter().find(|(u, _)| k.trains.contains(u) && self.makeable(g, *u)) else { continue };
            let (cost, time, supply) = (g.units[u].cost, g.units[u].build_ticks.max(1), g.units[u].supply2);
            for at in free_at {
                for _ in 0..(ticks - at) / time {
                    if matter < cost.matter as u64 || energy < cost.energy as u64 || room < supply {
                        break;
                    }
                    matter -= cost.matter as u64;
                    energy -= cost.energy as u64;
                    room -= supply;
                    out.push(u);
                }
            }
        }
        out
    }

    /// What could take the place of the army, were it lost: what the money there is and is
    /// coming in would make in the next three quarters of a minute, in the places there are.
    pub fn remake(&self, g: &Game) -> Vec<usize> {
        let army = g.world.units.iter().filter(|u| u.owner == self.player && g.units[u.kind].gather.is_empty()).map(|u| g.units[u.kind].supply2).sum();
        self.could_make(g, REMAKE_SECONDS * TICKS_PER_SECOND, army)
    }

    /// What's coming in, in matter a second.
    pub fn income_per_second(&self) -> u32 {
        (self.v4.income() * TICKS_PER_SECOND as u64 / 1000) as u32
    }

    /// The tactical layer's word on the army (see `Tactics::safety`).
    pub fn set_safety(&mut self, exposed: bool, incoming: bool, reckoned: u32, at_home: bool) {
        self.v4.exposed = exposed;
        self.v4.at_home = at_home;
        self.v4.incoming = incoming;
        self.v4.reckoned = reckoned;
    }

    /// Keeps money back for something that comes first and can't be paid for
    /// yet: what's bought after it this round has to leave this much.
    fn set_aside(&mut self, c: Cost) {
        self.reserve = Cost { matter: self.reserve.matter + c.matter, energy: self.reserve.energy + c.energy };
    }

    /// Workers, from every main building with a free slot: one at a time each,
    /// or with `fast` in every slot. Nothing else is allowed to hold a worker
    /// up: what one costs is set aside while it can't be paid for, and while
    /// one is being made, as much of the next as won't have come in by the
    /// time it's done (unless `hurried`: then the army comes before a worker
    /// that isn't due yet).
    fn workers4(&mut self, g: &mut Game, workers: usize, want: usize, fast: bool, hurried: bool) {
        let p = self.player;
        let wk = self.plan.worker;
        let cost = g.units[wk].cost;
        let mut short = want.saturating_sub(workers);
        for b in self.halls(g).into_iter().filter(|&b| self.runs(b)).collect::<Vec<u32>>() {
            loop {
                if short == 0 {
                    return;
                }
                let Some(bd) = g.building(b) else { break };
                let slots = g.building_kinds[bd.kind].slots as usize;
                let making = bd.queue.iter().chain(bd.active.iter().map(|a| &a.job)).filter(|j| matches!(j, Job::Train { kind, .. } if *kind == wk)).count();
                if bd.queue.len() + bd.active.len() >= slots || (!fast && making >= 1) {
                    // Busy. The next worker's cost, less what will have come in
                    // by the time this one's done, is kept back for it.
                    if !hurried && making >= 1 {
                        let left = bd.active.iter().filter(|a| matches!(a.job, Job::Train { kind, .. } if kind == wk)).map(|a| a.ticks_left).min().unwrap_or(g.units[wk].build_ticks) as u64;
                        let coming = (self.v4.income() * left / 1000) as u32;
                        self.set_aside(Cost { matter: cost.matter.saturating_sub(coming), energy: 0 });
                        short -= 1;
                    }
                    break;
                }
                let pl = g.player(p);
                if pl.supply_used2 + self.supply_queued(g) + g.units[wk].supply2 > pl.supply_cap2 {
                    return;
                }
                if !self.afford(g, cost) {
                    self.set_aside(cost);
                    return;
                }
                let job = if self.only.is_some() {
                    self.job_for_a_person(g)
                } else if self.energy_short4(g) > 0 {
                    Resource::Energy
                } else {
                    Resource::Matter
                };
                if g.queue_train(b, wk, Some(job)).is_err() {
                    break;
                }
                short -= 1;
            }
        }
    }

    /// How many more workers ought to be on energy than are.
    fn energy_short4(&self, g: &Game) -> usize {
        let on = g.jobs.iter().filter(|(id, r)| **r == Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == self.player)).count();
        self.energy_workers(g).saturating_sub(on)
    }

    /// Moves workers between matter and energy to keep as many on energy as
    /// are wanted. While energy is piled up far beyond matter, and still
    /// piling up, one fewer is kept on it every two seconds; while it's run
    /// low, and still running down, one more, up to as many as the army's
    /// units call for. (Taking them all off at once, and putting them all
    /// back, had a dozen workers walking to and fro all game.)
    fn staff_energy4(&mut self, g: &mut Game) {
        let p = self.player;
        // (Piled up: several times the dearest thing the army's units cost in it.)
        let dearest = self.plan.army.iter().map(|a| a.0).chain(self.plan.support.iter().map(|s| s.0)).map(|u| g.units[u].cost.energy).max().unwrap_or(0).max(50) as u64;
        let pl = g.player(p);
        if (g.world.tick / 12).is_multiple_of(4) {
            let (e, before) = (pl.energy(), self.v4.energy_before);
            if e >= 4 * dearest && pl.matter() * 3 < e && e >= before {
                self.v4.energy_trim += 1;
            } else if e < 3 * dearest / 2 && e <= before {
                self.v4.energy_trim = self.v4.energy_trim.saturating_sub(1);
            }
            self.v4.energy_before = e;
            let called_for = (self.energy_share(g) * self.workers(g) as f64 * 1.15).ceil() as usize;
            self.v4.energy_trim = self.v4.energy_trim.min(called_for);
        }
        let want = self.energy_workers(g);
        let on: Vec<u32> = g.jobs.iter().filter(|(id, r)| **r == Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == p)).map(|(id, _)| *id).collect();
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

    /// Against units that can't be seen, once the enemy has shown one or
    /// everything it takes to make one: a building that detects at every base
    /// (what it needs first goes to the front of the list), and a unit that
    /// detects to go with the army, two with a big one. They come before the
    /// army itself: what can't be seen can't be fought.
    fn detection4(&mut self, g: &mut Game, intel: &Intel) {
        // (Or, with its base not looked at lately, by the time it could have
        // one here: the buildings, which take about three quarters of a
        // minute to pay for and put up.)
        let lead = self.plan.detection.iter().map(|d| g.building_kinds[d.0].build_ticks).max().unwrap_or(0) as u64 + 45 * TICKS_PER_SECOND as u64;
        let due = intel.hider_due.is_some_and(|d| g.world.tick + lead >= d);
        let shown = intel.seen_invisible || intel.hiders_possible;
        if !(shown || due) {
            return;
        }
        let p = self.player;
        for (kind, count) in self.plan.detection.clone() {
            if count == Count::One {
                if self.have(g, kind) + self.pending(g, kind) == 0 && self.todo.iter().all(|t| t.0 != kind) {
                    self.wanted[kind] = (self.wanted[kind].0.max(1), Site::Main);
                    self.todo.push_front((kind, Site::Main));
                }
                continue;
            }
            if !self.requirements_met(g, kind) || !self.can_be_built(g, kind) {
                continue;
            }
            // The first base with none in reach, built or on its way. (One on
            // its way is measured from the middle of where it'll stand, as one
            // that's built is. It was from its north-west tile, which is a
            // tile nearer the bases north-west of it than its twin's is to
            // its own: `design/even-sides.md`.)
            let reach = g.building_combat[kind].sight;
            let (w, h) = (g.building_kinds[kind].w, g.building_kinds[kind].h);
            let middle = |x: i32, y: i32| Pos::new(x * TILE + w * TILE / 2, y * TILE + h * TILE / 2);
            let covered = |c: Pos| {
                g.buildings.iter().any(|b| b.owner == p && b.kind == kind && g.building_center(b).dist(c) < reach)
                    || g.tasks.iter().any(|(id, t)| matches!(t, Task::Build { kind: k, x, y, .. } if *k == kind && middle(*x, *y).dist(c) < reach) && g.world.unit(*id).is_some_and(|u| u.owner == p))
            };
            let Some(c) = self.hall_centres(g).into_iter().find(|&c| !covered(c)) else { continue };
            let cost = g.building_kinds[kind].cost;
            if g.spendable(p).1 < cost.energy as u64 {
                self.energy_for(g, intel, kind);
            } else if !self.afford(g, cost) {
                self.set_aside(cost);
            } else if let Some((x, y)) = self.site_by(g, intel, kind, c) {
                let _ = g.order_build(p, kind, x, y);
            }
        }
        // The unit: the cheapest that detects, moves and isn't a worker, once
        // it can be made. (Not on a guess: it's for going out with the army.)
        if !shown {
            return;
        }
        let faction = g.player(p).faction;
        let wk = self.plan.worker;
        let Some(d) = (0..g.units.len())
            .filter(|&u| g.units[u].faction == faction && u != wk && g.units[u].gather.is_empty() && g.combat_kinds[u].detects() && g.world.kinds[u].mask != 0 && self.makeable(g, u))
            .min_by_key(|&u| (total(g.units[u].cost), u))
        else {
            return;
        };
        let army2: u32 = g.world.units.iter().filter(|u| u.owner == p && g.units[u.kind].gather.is_empty() && crate::intel::fights(g, u.kind)).map(|u| g.units[u.kind].supply2).sum();
        let want = if army2 >= 120 { 2 } else if army2 >= 12 { 1 } else { 0 };
        if g.count_units(p, d) + self.making(g, d) >= want {
            return;
        }
        let cost = g.units[d].cost;
        let Some(b) = g.buildings.iter().filter(|b| b.owner == p && b.complete && g.building_kinds[b.kind].trains.contains(&d)).min_by_key(|b| (b.queue.len() + b.active.len(), b.id)).map(|b| b.id) else { return };
        if g.spendable(p).1 < cost.energy as u64 {
            self.v4.energy_wanted = true;
        } else if !self.afford(g, cost) {
            self.set_aside(cost);
        } else {
            let _ = g.queue_train(b, d, None);
        }
    }

    /// Turns units into what they're to become (`Plan::changes`), the furthest below its share
    /// first: ones near a building of this side's with no enemy in sight, as each stands still
    /// for as long as it takes, and never more than a few at once. One that can't be paid for
    /// yet has its cost set aside.
    fn change_units(&mut self, g: &mut Game, intel: &Intel) {
        if self.plan.changes.is_empty() {
            return;
        }
        let p = self.player;
        let fighters = g.world.units.iter().filter(|u| u.owner == p && g.units[u.kind].gather.is_empty()).count();
        let total_share: i64 = self.plan.army.iter().map(|a| a.1 as i64).sum::<i64>().max(1);
        let all: i64 = self.plan.army.iter().map(|a| self.supply_of(g, a.0) as i64).sum();
        for _ in 0..4 {
            let becoming: Vec<usize> = g.world.units.iter().filter(|u| u.owner == p).filter_map(|u| g.fighter(u.id)?.morph).map(|m| m.0).collect();
            if becoming.len() * CHANGING_AT_ONCE > fighters {
                return;
            }
            let done = |b: usize| g.buildings.iter().any(|o| o.owner == p && o.complete && g.building_kinds[o.kind].counts_as.contains(&b));
            let mut short: Vec<(i64, usize, usize)> = Vec::new();
            for &(from, into, share) in &self.plan.changes {
                let n = g.count_units(p, into) + becoming.iter().filter(|&&k| k == into).count();
                let over = n as i64 * g.units[into].supply2.max(1) as i64 * total_share - share as i64 * all;
                if over < 0 && g.units[into].requires.iter().all(|&r| done(r)) {
                    short.push((over, from, into));
                }
            }
            short.sort();
            let near = |at: Pos, of: Pos| at.dist(of) < CHANGES_WITHIN * TILE as i64;
            let ready = |from: usize| {
                g.world.units.iter().find(|u| {
                    u.owner == p
                        && u.kind == from
                        && !u.hidden
                        && !self.on_jobs.contains(&u.id)
                        && g.fighter(u.id).is_some_and(|f| f.morph.is_none())
                        && g.buildings.iter().any(|b| b.owner == p && near(g.building_center(b), u.pos))
                        && !intel.seen.iter().any(|s| near(s.pos, u.pos))
                })
            };
            let room = g.player(p).supply_cap2.saturating_sub(g.player(p).supply_used2 + self.supply_queued(g));
            let next = short.iter().find_map(|&(_, from, into)| {
                let fits = g.units[into].supply2 <= g.units[from].supply2 + room;
                ready(from).filter(|_| fits).map(|u| (u.id, into))
            });
            let Some((unit, into)) = next else { return };
            let cost = g.units[into].cost;
            if g.spendable(p).1 < cost.energy as u64 {
                self.v4.energy_wanted = true;
                return;
            }
            if !self.afford(g, cost) {
                self.set_aside(cost);
                return;
            }
            let id = g.world.kinds[into].id.clone();
            if g.transform(unit, &id).is_err() {
                return;
            }
        }
    }

    /// Something that's wanted is short of energy alone: energy's wanted, and
    /// an energy building first if there's none (it goes to the front of the
    /// list). Whether one was put there.
    fn energy_for(&mut self, g: &Game, intel: &Intel, kind: usize) -> bool {
        self.v4.energy_wanted = true;
        if let Some(eb) = self.plan.energy_building
            && eb != kind
            && self.rooms(g, Resource::Energy) == 0
            && self.have(g, eb) + self.pending(g, eb) == 0
            && self.todo.iter().all(|t| t.0 != eb)
            && self.site(g, intel, eb, Site::Energy).is_some()
        {
            self.wanted[eb] = (self.wanted[eb].0 + 1, Site::Energy);
            self.todo.push_front((eb, Site::Energy));
            return true;
        }
        false
    }

    /// A place for a building beside a main building: the nearest that's
    /// free, going round it outward.
    fn site_by(&self, g: &Game, intel: &Intel, kind: usize, centre: Pos) -> Option<(i32, i32)> {
        let p = self.player;
        let (w, h) = (g.building_kinds[kind].w, g.building_kinds[kind].h);
        let level_at = intel.frame.tile(centre);
        let mut ways: Option<Ways> = None;
        let coming = self.coming(g);
        for r in 3..14i32 {
            for (x, y) in crate::frame::ring(&intel.frame, centre, w, h, r, 0) {
                if g.can_place(p, kind, x, y) && Builder::clear_of(&coming, x, y, w, h) && clear_around(g, x, y, w, h) && same_level(g, level_at, (x, y)) && ways.get_or_insert_with(|| Ways::new(g, intel, p).with_coming(coming.clone())).keeps_open(g, kind, x, y) {
                    return Some((x, y));
                }
            }
        }
        None
    }

    /// Whether there are places enough to make all the army there's supply for in
    /// `WHOLE_ARMY_SECONDS`, counting those on their way. Each counts for what it would make of
    /// the army as it's planned, or if it makes none of that, for the fighters it can make. (The
    /// first of a kind of building goes up all the same.)
    fn places_enough(&self, g: &Game, building: usize) -> bool {
        if self.level < 5 {
            return false;
        }
        let p = self.player;
        let sent = g.tasks.iter().filter(|(id, _)| g.world.unit(**id).is_some_and(|u| u.owner == p)).filter_map(|(_, t)| if let Task::Build { kind, .. } = t { Some(*kind) } else { None });
        let there: Vec<usize> = g.buildings.iter().filter(|b| b.owner == p).map(|b| b.kind).chain(sent).chain(self.todo.iter().map(|t| t.0)).collect();
        if !there.contains(&building) {
            return false;
        }
        // (In thousandths of the halves supply's counted in.)
        let makes = |kind: usize| -> u64 {
            let k = &g.building_kinds[kind];
            let mut units: Vec<(usize, u32)> = self.plan.army.iter().copied().filter(|a| k.trains.contains(&a.0)).collect();
            if units.is_empty() {
                units = k.trains.iter().filter(|&&u| g.units[u].gather.is_empty() && crate::intel::fights(g, u)).map(|&u| (u, 1)).collect();
            }
            let shares: u64 = units.iter().map(|u| u.1 as u64).sum();
            let takes: u64 = units.iter().map(|&(u, share)| share as u64 * g.units[u].build_ticks as u64 * 1000 / g.units[u].supply2.max(1) as u64).sum();
            (k.slots as u64 * (WHOLE_ARMY_SECONDS * TICKS_PER_SECOND) as u64 * shares * 1_000_000).checked_div(takes).unwrap_or(0)
        };
        let workers = self.workers(g) as u64 * g.units[self.plan.worker].supply2 as u64;
        let army = ((g.rules.max_supply * 2.0) as u64).saturating_sub(workers);
        there.into_iter().map(makes).sum::<u64>() >= army * 1000
    }

    /// Whether too many of the places that make these units stand idle, or
    /// aren't finished yet, for another to be any use (`IDLE_PLACES`). One
    /// that's on its way counts too, but for as many as there's the money to
    /// fill as well as put another up. (With no place finished yet, and so
    /// nothing that could be made, none of them counted: bot v5 put up two to
    /// four at once, with no fighter out and nothing left to make one with.)
    fn places_idle(&self, g: &Game, units: &[usize], matter: u64) -> bool {
        let p = self.player;
        let makes = |kind: usize| g.building_kinds[kind].trains.iter().any(|u| units.contains(u));
        let slots = |kind: usize| g.building_kinds[kind].slots as usize;
        let (mut all, mut idle, mut coming) = (0, 0, 0);
        for b in g.buildings.iter().filter(|b| b.owner == p && makes(b.kind)) {
            all += slots(b.kind);
            if b.complete {
                idle += slots(b.kind).saturating_sub(b.active.len() + b.queue.len());
            } else {
                coming += slots(b.kind);
            }
        }
        for (id, t) in &g.tasks {
            if let Task::Build { kind, .. } = t
                && makes(*kind)
                && g.world.unit(*id).is_some_and(|u| u.owner == p)
            {
                all += slots(*kind);
                coming += slots(*kind);
            }
        }
        let faction = g.player(p).faction;
        let unit = units.iter().map(|&u| g.units[u].cost.matter).max().unwrap_or(0).max(1) as u64;
        let place = (0..g.building_kinds.len()).filter(|&k| g.building_kinds[k].faction == faction && makes(k)).map(|k| g.building_kinds[k].cost.matter).min().unwrap_or(0) as u64;
        let filled = (matter.saturating_sub(place) / unit) as usize;
        (idle + coming.saturating_sub(filled)) * 100 > IDLE_PLACES * all
    }

    /// Whether the enemy's been seen with more places to make an army than
    /// this side has: by what they'd turn out working flat out (those still
    /// going up counted, on both sides, and with `listed` this side's on its
    /// list), and no more than this side's income would pay for. A place to make the army
    /// takes far longer to put up than the army takes to make, so it's the
    /// one thing that can't wait until the army's wanted.
    fn outbuilt(&self, g: &Game, intel: &Intel, listed: bool) -> bool {
        let p = self.player;
        let rate = |kind: usize| -> u64 {
            let k = &g.building_kinds[kind];
            k.trains.iter().filter(|&&u| g.units[u].gather.is_empty() && crate::intel::fights(g, u)).map(|&u| total(g.units[u].cost) as u64 * 1000 / g.units[u].build_ticks.max(1) as u64).max().unwrap_or(0) * k.slots as u64
        };
        let theirs: u64 = intel.known.values().map(|k| rate(k.kind)).sum();
        let mine: u64 = g.buildings.iter().filter(|b| b.owner == p).map(|b| rate(b.kind)).sum::<u64>()
            + g.tasks.iter().filter(|(id, _)| g.world.unit(**id).is_some_and(|w| w.owner == p)).filter_map(|(_, t)| if let Task::Build { kind, .. } = t { Some(rate(*kind)) } else { None }).sum::<u64>()
            + if listed { self.todo.iter().map(|t| rate(t.0)).sum::<u64>() } else { 0 };
        mine * 4 < theirs.min(self.v4.income()) * 3
    }

    /// What the army's units still need built, for each unit that needs
    /// anything: requirements first.
    fn missing_tech(&self, g: &Game) -> Vec<(usize, Vec<usize>)> {
        let got = |b: usize| self.have(g, b) + self.pending(g, b) > 0;
        let Some(c) = self.composer.as_ref() else { return Vec::new() };
        self.plan.army.iter().map(|a| a.0).chain(self.plan.changes.iter().map(|c| c.1)).filter_map(|u| c.tech_for(u).map(|t| (u, t.iter().copied().filter(|&b| !got(b)).collect::<Vec<usize>>()))).collect()
    }

    /// Adds to the list of buildings to put up, by what's short. See the top
    /// of this file for the order.
    #[allow(clippy::too_many_arguments)]
    fn projects4(&mut self, g: &Game, intel: &Intel, workers: usize, want_workers: usize, exposed: bool, army_first: bool, parity: bool, fast: bool) {
        let p = self.player;
        let wk = self.plan.worker;
        let (matter, _) = g.spendable(p);
        let listed = |s: &Builder, kind: usize| s.todo.iter().any(|t| t.0 == kind);
        let coming = |s: &Builder, kind: usize| listed(s, kind) || s.pending(g, kind) > 0 || g.buildings.iter().any(|b| b.owner == p && b.kind == kind && !b.complete);
        let cost_of = |bs: &[usize]| -> u32 { bs.iter().map(|&b| total(g.building_kinds[b].cost)).sum() };
        let tech = self.missing_tech(g);
        let danger = exposed;

        // Money nothing's waiting for: more than the next round of workers
        // takes. It isn't left in the bank.
        let worker_slots: u32 = self.halls(g).iter().filter_map(|&h| g.building(h)).map(|h| g.building_kinds[h.kind].slots).sum();
        let spare = matter.saturating_sub((self.reserve.matter + g.units[wk].cost.matter * worker_slots.max(1)) as u64);

        // Something to make the army with, if there's nothing yet: the
        // buildings for whichever of its units takes least. It's started in
        // time to be ready as the workers run out of room, or at once when
        // the enemy's army is the stronger, it's seen to have the like
        // itself, or there's money to spare for it. It goes to the front of
        // the list.
        if !tech.is_empty() && tech.iter().all(|t| !t.1.is_empty()) {
            let first = tech.iter().min_by_key(|t| (cost_of(&t.1), t.1.len(), t.0)).unwrap().1.clone();
            let lead: u32 = first.iter().map(|&b| g.building_kinds[b].build_ticks).sum();
            if danger || enemy_can_fight(g, intel) || workers + self.workers_during(g, lead, fast) >= want_workers || spare >= cost_of(&first) as u64 {
                for &b in first.iter().rev() {
                    if listed(self, b) {
                        self.bring_forward(b);
                    } else {
                        self.wanted[b] = (self.wanted[b].0 + 1, Site::Main);
                        self.todo.push_front((b, Site::Main));
                    }
                }
            }
        }

        // Energy, when more workers are wanted on it than there's room for.
        if let Some(e) = self.plan.energy_building
            && self.energy_demand(g) > self.rooms(g, Resource::Energy)
            && !coming(self, e)
            && self.requirements_met(g, e)
            && self.site(g, intel, e, Site::Energy).is_some()
        {
            self.want(e, Site::Energy);
        }

        // A new base, started in time to be ready as the workers run out of
        // places to work. Not with the enemy's army the stronger, unless
        // there's money to spare for it.
        // (Or, with money to spare, when the main buildings there are would
        // take a minute and a half to make the workers there's room for:
        // another makes them too.)
        let lack = want_workers.saturating_sub(workers);
        let slots: u32 = self.halls(g).iter().filter_map(|&b| g.building(b)).map(|b| if fast { g.building_kinds[b.kind].slots } else { 1 }).sum();
        let slow = !danger && lack as u32 * g.units[wk].build_ticks > slots * 90 * TICKS_PER_SECOND && self.plan.hall.is_some_and(|h| spare >= total(g.building_kinds[h].cost) as u64);
        if let Some(h) = self.plan.hall
            && ((workers + 1 + self.workers_during(g, g.building_kinds[h].build_ticks, fast) >= want_workers && want_workers < self.plan.max_workers) || slow)
            && (!danger || parity || matter >= g.building_kinds[h].cost.matter as u64 + 300)
            && self.halls(g).len() < 8
            && !coming(self, h)
            && self.requirements_met(g, h)
            && self.site(g, intel, h, Site::Expansion).is_some()
        {
            self.want(h, Site::Expansion);
        }

        // Another place to make the army. With the army wanted, when what's
        // coming in is more than the places there are (or on their way) can
        // spend: reckoned for when a new one would be ready, with the workers
        // there'll be by then. And any time, when every one is busy and
        // money's left over.
        let makeable: Vec<usize> = self.plan.army.iter().map(|a| a.0).filter(|&u| self.makeable(g, u)).collect();
        let soon: Vec<usize> = tech.iter().filter(|t| t.1.is_empty()).map(|t| t.0).collect();
        // (What a building spends flat out, in thousandths of matter a tick.)
        let spends = |kind: usize, keep_one: bool| -> u64 {
            let k = &g.building_kinds[kind];
            let slots = if keep_one && k.trains.contains(&wk) { k.slots.saturating_sub(1) } else { k.slots } as u64;
            k.trains.iter().filter(|u| soon.contains(u)).map(|&u| g.units[u].cost.matter as u64 * 1000 / g.units[u].build_ticks.max(1) as u64).max().unwrap_or(0) * slots
        };
        let round: u32 = g
            .buildings
            .iter()
            .filter(|b| b.owner == p && b.complete)
            .map(|b| {
                let k = &g.building_kinds[b.kind];
                k.trains.iter().filter(|u| makeable.contains(u)).map(|&u| g.units[u].cost.matter).max().unwrap_or(0) * k.slots
            })
            .sum();
        let pl = g.player(p);
        let supply_left = (g.rules.max_supply * 2.0) as u32 > pl.supply_used2 + 8;
        let outbuilt = self.outbuilt(g, intel, true);
        // Bot v5, with supply short and money to spare: places for the units that are worth
        // the most for their supply, whether or not there's supply left for more of them now.
        if self.v4.rich {
            let army: Vec<usize> = self.plan.army.iter().map(|a| a.0).filter(|u| soon.contains(u)).collect();
            let best = self.dear(g, &army).into_iter().find_map(|u| {
                let b = self.composer.as_ref()?.producer(u)?;
                (g.building_kinds[b].upgraded_from.is_none() && self.requirements_met(g, b) && self.can_be_built(g, b) && !self.places_enough(g, b)).then_some((u, b))
            });
            if let Some((u, b)) = best {
                let k = &g.building_kinds[b];
                let on_way = self.todo.iter().filter(|t| t.0 == b).count() + self.pending(g, b) + g.buildings.iter().filter(|o| o.owner == p && o.kind == b && !o.complete).count();
                // (`have` has those going up in it already, so they count twice, which holds it
                // back a little. Counted once, it put up more and won 3.1 +-2.2 points less over
                // 56 pairs, 2026-12-22.)
                let places = ((on_way + self.have(g, b)) as u32 * k.slots) as u64;
                let takes = places * g.units[u].cost.matter as u64 * (REMAKE_SECONDS * TICKS_PER_SECOND) as u64 / g.units[u].build_ticks.max(1) as u64;
                if on_way < 3 && takes < matter && matter >= (k.cost.matter * (on_way as u32 + 1)) as u64 {
                    let site = if Some(b) == self.plan.hall && self.site(g, intel, b, Site::Expansion).is_some() { Site::Expansion } else { Site::Main };
                    self.want(b, site);
                }
            }
        }
        if supply_left {
            // (The unit furthest below its share first. Bot v5's shares here are the best army's
            // there is: the one it's making keeps to the places there are, so it seldom asks for
            // another. It wants places only for what's below its share, and only while those that
            // make it aren't idle: then it's money that's short. Going by the army it's making,
            // and by whether the places for all of that together stood idle, it won 47.8 +-1.7%
            // of 224 matches against this, 2026-12-23. But a place that something else in the
            // plan comes out of, and is short of, isn't one too many for there being enough of
            // what can be made in it yet: a Zerg that wanted Hydralisks had no second Hatchery,
            // having Zerglings enough.)
            let best = self.composer.as_ref().and_then(|c| c.best_army(g)).map(|a| crate::planner::split_changes(g, a).0);
            let planned = best.as_ref().unwrap_or(&self.plan.army);
            let mut by_need: Vec<(i64, usize)> = Vec::new();
            let total_share: i64 = planned.iter().map(|a| a.1 as i64).sum::<i64>().max(1);
            let have: Vec<i64> = planned.iter().map(|(k, _)| self.supply_of(g, *k) as i64).collect();
            let all: i64 = have.iter().sum::<i64>().max(1);
            let got = |u: usize| self.composer.as_ref()?.tech_for(u)?.iter().all(|&b| self.have(g, b) + self.pending(g, b) > 0).then_some(u);
            let mut army: Vec<usize> = planned.iter().filter_map(|a| got(a.0)).collect();
            if self.level >= 5 {
                army.retain(|&u| !self.places_idle(g, &[u], matter));
                if !danger && self.supply_past(g, DEAR_AT) {
                    army = self.dear(g, &army);
                }
            }
            let over = |i: usize| have[i] * total_share - planned[i].1 as i64 * all;
            let place = |u: usize| self.composer.as_ref().and_then(|c| c.producer(u));
            for (i, &(u, _)) in planned.iter().enumerate() {
                let short = || (0..planned.len()).any(|j| over(j) <= 0 && place(planned[j].0) == place(u));
                if army.contains(&u) && (self.level < 5 || short()) {
                    by_need.push((over(i), u));
                }
            }
            by_need.sort();
            for (_, u) in by_need {
                let Some(b) = self.composer.as_ref().and_then(|c| c.producer(u)) else { continue };
                let k = &g.building_kinds[b];
                if k.upgraded_from.is_some() || !self.requirements_met(g, b) || !self.can_be_built(g, b) || listed(self, b) || self.places_enough(g, b) {
                    continue;
                }
                // What's coming in by the time one would be ready, what the
                // workers will still be taking of it, and what the army's
                // places can spend.
                let then = (workers + self.workers_during(g, k.build_ticks, fast)).min(want_workers);
                let income = self.v4.income() * then as u64 / workers.max(1) as u64;
                let on_workers = if then < want_workers {
                    self.halls(g).iter().filter_map(|&h| g.building(h)).map(|h| if fast { g.building_kinds[h.kind].slots as u64 } else { 1 }).sum::<u64>() * g.units[wk].cost.matter as u64 * 1000 / g.units[wk].build_ticks.max(1) as u64
                } else {
                    0
                };
                let capacity: u64 = g.buildings.iter().filter(|o| o.owner == p).map(|o| spends(o.kind, then < want_workers)).sum::<u64>()
                    + g.tasks.iter().filter(|(id, _)| g.world.unit(**id).is_some_and(|w| w.owner == p)).filter_map(|(_, t)| if let Task::Build { kind, .. } = t { Some(spends(*kind, then < want_workers)) } else { None }).sum::<u64>();
                let busy = g.buildings.iter().filter(|o| o.owner == p && o.kind == b).all(|o| o.complete && o.active.len() >= g.building_kinds[o.kind].slots as usize);
                // (While it's safe the army only gets what's left over, so
                // it's only the second that counts. With the army wanted,
                // what's in the bank is to be spent as well, inside half a
                // minute; and if the army comes before workers, the workers
                // aren't counted on to take any of it.)
                let banked = matter * 1000 / (30 * TICKS_PER_SECOND as u64);
                let short = exposed && income + banked > if army_first { 0 } else { on_workers } + capacity && matter >= k.cost.matter as u64;
                // (Two at a time, if there's the money for both.)
                let on_way = self.todo.iter().filter(|t| t.0 == b).count() + self.pending(g, b) + g.buildings.iter().filter(|o| o.owner == p && o.kind == b && !o.complete).count();
                let over = busy && on_way < 2 && matter >= (k.cost.matter * (on_way as u32 + 1) + round) as u64;
                // (And ahead of need, where a place is cheap for what it
                // turns out: one that costs less than half of what it would
                // make in the time it takes to put up. Waiting until the
                // army's wanted would lose more than the place costs, so
                // there are enough of them to spend all that's coming in.)
                let cheap = total(k.cost) as u64 * 2000 <= spends(b, false) * k.build_ticks as u64;
                let ahead = cheap && income > capacity && matter >= k.cost.matter as u64;
                if short || over || outbuilt || ahead {
                    // (A main building that makes the army goes where it can
                    // gather too, if there's a spot.)
                    let site = if Some(b) == self.plan.hall && self.site(g, intel, b, Site::Expansion).is_some() { Site::Expansion } else { Site::Main };
                    self.want(b, site);
                    break;
                }
            }
        }
        // The buildings the rest of the army needs, cheapest first, kept in
        // proportion to the army and what's in the bank. (What costs next to
        // nothing beside the army doesn't wait for a quiet moment, or for
        // what's ahead of it on the list: a better unit a little sooner is
        // worth more than the few it costs.)
        let army_worth: u32 = g.world.units.iter().filter(|u| u.owner == p && g.units[u.kind].gather.is_empty()).map(|u| crate::planner::worth(g, u.kind)).sum();
        let mut rest: Vec<&(usize, Vec<usize>)> = tech.iter().filter(|t| !t.1.is_empty()).collect();
        rest.sort_by_key(|t| (cost_of(&t.1), t.0));
        let spare = (matter as u32).saturating_sub(self.reserve.matter);
        // (Bot v5, with the enemy's army the stronger, has an army worth what
        // the buildings cost before it buys them. Bot v4 bought the first
        // uncommon's building with no fighter out and a rush at its door.)
        let bare = |t: &(usize, Vec<usize>)| self.level >= 5 && exposed && army_worth < cost_of(&t.1);
        let at_once = if self.level >= 5 { TECH_SECONDS_V5 } else { TECH_SECONDS } * TICKS_PER_SECOND as u64;
        if let Some(t) = rest.first()
            && !bare(t)
            && !makeable.is_empty()
            && t.1.iter().all(|&b| !coming(self, b))
            && (cost_of(&t.1) * 8 <= army_worth + spare || (!self.pressed && cost_of(&t.1) as u64 * 1000 <= self.v4.income() * at_once))
        {
            for &b in t.1.iter().rev() {
                self.wanted[b] = (self.wanted[b].0 + 1, Site::Main);
                self.todo.push_front((b, Site::Main));
            }
            return;
        }
        if !self.todo.is_empty() {
            return;
        }
        if let Some(t) = rest.first()
            && !danger
            && !makeable.is_empty()
            && cost_of(&t.1) * 2 <= army_worth + spare
        {
            for &b in &t.1 {
                self.want(b, Site::Main);
            }
            return;
        }

        // And a building for research that improves the army, the same way. (Bot v5 goes by the
        // army alone, and not by what's in the bank with it: 225 there bought Zerg an Evolution
        // Chamber before its Spawning Pool, with no fighter till a minute and a half after. Without
        // that it won 45 and lost 15 of 64 against itself, 2026-12-24.)
        let carries = army_worth + if self.level >= 5 { 0 } else { spare };
        if !danger && self.plan.research {
            let faction = g.player(p).faction;
            let got = |s: &Builder, b: usize| s.have(g, b) + s.pending(g, b) > 0;
            let mut best: Option<(f64, usize)> = None;
            for b in (0..g.building_kinds.len()).filter(|&b| g.building_kinds[b].faction == faction) {
                let k = &g.building_kinds[b];
                if got(self, b) || k.upgraded_from.is_some() || !self.can_be_built(g, b) || !self.requirements_met(g, b) {
                    continue;
                }
                let benefit: u32 = k.research.iter().map(|r| self.plan.army.iter().filter(|(u, _)| crate::planner::improves(g, *u, &r.id)).map(|(_, s)| *s).sum::<u32>()).sum();
                let value = benefit as f64 / total(k.cost).max(1) as f64;
                if benefit > 0 && total(k.cost) * 3 <= carries && best.is_none_or(|(v, _)| value > v) {
                    best = Some((value, b));
                }
            }
            if let Some((_, b)) = best {
                self.want(b, Site::Main);
            }
        }
    }

    /// Goes down the list of buildings to put up, in order: all of them, or
    /// (`army`) only those for the army, or only the main buildings. Each is
    /// ordered if it can be paid for. The first `reserves` of those that
    /// can't have their cost set aside, so what's after them spends only
    /// what's over. One that can't go up yet is passed over.
    fn build_listed(&mut self, g: &mut Game, intel: &Intel, army: Option<bool>, mut reserves: usize) {
        let p = self.player;
        let hall = self.plan.hall;
        let mut i = 0;
        while i < self.todo.len() {
            let (kind, site) = self.todo[i];
            if army.is_some_and(|a| a == (Some(kind) == hall)) {
                i += 1;
                continue;
            }
            let cost = g.building_kinds[kind].cost;
            let mut set_aside = |s: &mut Builder, c: Cost| {
                if reserves > 0 {
                    reserves -= 1;
                    s.set_aside(c);
                }
            };
            // Short of energy? Then energy's wanted. (And nothing's kept back
            // for it meanwhile: the matter has other uses till the energy's in.)
            let (_, e) = g.spendable(p);
            if e < (cost.energy + self.reserve.energy) as u64 {
                // An energy building comes first, if that's what's missing.
                if self.energy_for(g, intel, kind) {
                    return;
                }
                // No way of getting any, and it's been a minute: give it up.
                let hopeless = self.rooms(g, Resource::Energy) == 0 && self.plan.energy_building.is_none_or(|eb| self.have(g, eb) + self.pending(g, eb) == 0 && self.todo.iter().all(|t| t.0 != eb));
                if self.v4.energy_waits > 120 && hopeless {
                    self.todo.remove(i);
                    self.wanted[kind].0 = self.wanted[kind].0.saturating_sub(1);
                    continue;
                }
                i += 1;
                continue;
            }
            // One that comes by upgrading a building.
            if g.building_kinds[kind].upgraded_from.is_some() && g.check_build(p, kind) == Err(Refusal::NoBuilder) {
                match self.upgrade_site(g, kind) {
                    Some((b, Ok(_))) if self.afford(g, cost) => {
                        if g.queue_upgrade(b, kind).is_ok() {
                            self.todo.remove(i);
                            continue;
                        }
                    }
                    Some((_, Ok(_) | Err(Refusal::CantAfford))) => set_aside(self, cost),
                    _ => {}
                }
                i += 1;
                continue;
            }
            match g.check_build(p, kind) {
                Err(Refusal::Missing(_)) | Err(Refusal::NoBuilder) | Err(Refusal::NotYours) => {}
                // (From level 5 one that can't be paid for isn't found a place yet: that's 9 ms
                // of looking where a base is full, and a side that had lost six of its buildings
                // and could pay for none of them looked for all six twice a second. 2026-12-23.)
                _ if self.level >= 5 && matches!(site, Site::Main | Site::Defense) && !self.afford(g, cost) => set_aside(self, cost),
                Ok(_) | Err(_) => match self.site(g, intel, kind, site) {
                    None => {
                        // Nowhere to put it: drop it.
                        self.todo.remove(i);
                        self.wanted[kind].0 = self.wanted[kind].0.saturating_sub(1);
                        continue;
                    }
                    Some(_) if !self.afford(g, cost) => set_aside(self, cost),
                    Some((x, y)) => {
                        if g.order_build(p, kind, x, y).is_ok() {
                            self.todo.remove(i);
                            continue;
                        }
                    }
                },
            }
            i += 1;
        }
    }

    /// One round of decisions, bot v4's way. Call it every tick; it acts twice
    /// a second.
    pub(super) fn act4(&mut self, g: &mut Game, intel: &Intel) {
        if !(g.world.tick + self.turn as u64 * 5).is_multiple_of(12) {
            return;
        }
        let p = self.player;
        let wk = self.plan.worker;
        self.reserve = Cost::default();
        if self.v4.first_base == 0 {
            self.v4.first_base = self.rooms(g, Resource::Matter).max(8);
        }
        let tick = g.world.tick;
        self.v4.gathered.push_back((tick, g.player(p).gathered_matter_milli));
        while self.v4.gathered.front().is_some_and(|s| s.0 + 20 * (TICKS_PER_SECOND as u64) < tick) {
            self.v4.gathered.pop_front();
        }

        // The army, chosen again every ten seconds to suit what's been seen of
        // the enemy's, and the buildings it needs.
        if self.recompose_due(g) {
            self.recompose(g, intel);
        }
        // Buildings that were called for and are gone go back on the list, a
        // main building first.
        for kind in 0..self.wanted.len() {
            let (n, site) = self.wanted[kind];
            if n == 0 {
                continue;
            }
            let listed = self.todo.iter().filter(|t| t.0 == kind).count();
            let missing = n.saturating_sub(self.have(g, kind) + self.pending(g, kind) + listed);
            for _ in 0..missing {
                if g.building_kinds[kind].trains.contains(&wk) {
                    self.todo.push_front((kind, Site::Expansion));
                } else {
                    self.todo.push_back((kind, site));
                }
            }
        }

        // How things stand. Exposed: the enemy's army would come off the
        // better at home (the tactical layer's tried it). An emergency: it's
        // exposed and that army's on its way. Behind: the enemy's been seen
        // with more workers, or more bases, than this side has.
        let exposed = self.v4.exposed;
        let emergency = exposed && self.v4.incoming;
        self.pressed = emergency;
        let workers = self.workers(g);
        // (Bot v5: supply's what's short, and there's money to spare.)
        self.v4.rich = self.level >= 5 && self.supply_past(g, DEAR_AT) && self.banked(g, SPARE_SECONDS);
        let mut want_workers = self.worker_target4(g);
        if self.level >= 5 && workers * 2 >= want_workers && self.supply_past(g, WORKERS_DONE_AT) && self.banked(g, WORKERS_DONE_SECONDS) {
            want_workers = want_workers.min(workers);
        }
        let bases = g.buildings.iter().filter(|b| b.owner == p && g.building_kinds[b.kind].trains.contains(&wk)).count() + self.plan.hall.map_or(0, |h| self.pending(g, h));
        let enemy_bases = intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty()).count();
        let parity = enemy_bases > bases;
        let behind = parity || intel.enemy_workers().count() > workers;
        let army_first = emergency || (exposed && !behind);

        // Buildings that shoot, when a tried fight says the enemy would win
        // even at home: as many as it takes, two going up at a time.
        if self.towers_wanted
            && let Some((kind, _)) = self.plan.defense
            && self.have(g, kind) < 16
            && self.pending(g, kind) + self.todo.iter().filter(|t| t.0 == kind).count() + g.buildings.iter().filter(|b| b.owner == p && b.kind == kind && !b.complete).count() < 2
            && g.check_build(p, kind).is_ok()
        {
            self.wanted[kind] = (self.wanted[kind].0 + 1, Site::Defense);
            self.todo.push_front((kind, Site::Defense));
        }

        // The army's money, when it comes first: what it would take to fill
        // every free slot in the places that make it. Workers and buildings
        // spend only what's in the bank beyond that.
        let army_money = |s: &Builder, g: &Game| -> u32 {
            let makeable: Vec<usize> = s.plan.army.iter().map(|a| a.0).filter(|&u| s.makeable(g, u)).collect();
            let wanted: u32 = g
                .buildings
                .iter()
                .filter(|b| b.owner == p && b.complete)
                .map(|b| {
                    let k = &g.building_kinds[b.kind];
                    let free = (k.slots as usize).saturating_sub(b.queue.len() + b.active.len()) as u32;
                    k.trains.iter().filter(|u| makeable.contains(u)).map(|&u| g.units[u].cost.matter).max().unwrap_or(0) * free
                })
                .sum();
            wanted.min(g.spendable(p).0 as u32)
        };

        // Spending, in order. Supply first; then, against an enemy that can
        // hide, something that sees it.
        self.v4.energy_wanted = false;
        self.supply4(g, intel);
        self.detection4(g, intel);
        let halls = self.halls(g);
        let several = halls.iter().filter_map(|&b| g.building(b)).any(|b| g.building_kinds[b.kind].slots > 1);
        let fast = several && workers < self.v4.first_base && !exposed;
        let hall_army = fast && halls.len() == 1 && self.only_halls_train(g);
        self.projects4(g, intel, workers, want_workers, exposed, army_first, parity, fast);
        if emergency {
            // The army's units; then what makes them, workers and the rest,
            // out of what's over.
            self.train_army(g, false, wk);
            let kept = army_money(self, g);
            self.set_aside(Cost { matter: kept, energy: 0 });
            self.build_listed(g, intel, Some(true), 0);
            self.workers4(g, workers, want_workers, false, true);
            self.build_listed(g, intel, Some(false), 0);
        } else if army_first {
            // The same, but one building for the army may keep its cost back.
            self.build_listed(g, intel, Some(true), 1);
            self.change_units(g, intel);
            self.train_army(g, false, wk);
            let kept = army_money(self, g);
            self.set_aside(Cost { matter: kept, energy: 0 });
            self.workers4(g, workers, want_workers, false, true);
            self.build_listed(g, intel, Some(false), 0);
        } else if exposed {
            // Behind in both: workers, a base to match the enemy's, a
            // building for the army, and the army.
            self.workers4(g, workers, want_workers, false, false);
            self.build_listed(g, intel, Some(false), if parity { 1 } else { 0 });
            self.build_listed(g, intel, Some(true), 1);
            self.change_units(g, intel);
            self.train_army(g, workers < want_workers, wk);
        } else {
            // Safe: workers, the buildings in order, research, and the army
            // out of what's left. (But a place to make the army first, with
            // the enemy seen to have more of them.)
            if self.outbuilt(g, intel, false) {
                self.build_listed(g, intel, Some(true), 1);
            }
            self.workers4(g, workers, want_workers, fast, false);
            self.build_listed(g, intel, None, usize::MAX);
            if self.plan.research {
                self.research(g, Some(SAVE_AT));
            }
            if !hall_army {
                self.change_units(g, intel);
                self.train_army(g, workers < want_workers, wk);
            }
        }
        self.v4.energy_waits = if self.v4.energy_wanted { self.v4.energy_waits + 1 } else { 0 };
        self.staff_energy4(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::cards::{Deck, faction, setups};

    /// A match of a deck drafted on a setup against itself.
    fn drafted(setup: &str, seed: u64, bots: [&str; 2], minutes: u32) -> (Game, [crate::Bot; 2]) {
        let at = setups().iter().position(|s| s.id == setup).unwrap();
        let team = faction(&Deck::drafted_on(at, seed)).unwrap().to_toml();
        let mut m = crate::matches::Setup::new([0, 0], bots, seed, minutes);
        m.custom = [Some(team.clone()), Some(team)];
        m.start().unwrap()
    }

    /// Puts up one of player 1's buildings, as near its first as there's a place.
    fn put_up(g: &mut Game, id: &str, complete: bool) -> u32 {
        let home = g.building_center(g.buildings.iter().find(|b| b.owner == 1).unwrap()).tile();
        let k = g.building_kind_index(g.player(1).faction, id).unwrap();
        let (x, y) = (3i32..40)
            .flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (r, dx, dy))))
            .filter(|(r, dx, dy)| dx.abs() == *r || dy.abs() == *r)
            .map(|(_, dx, dy)| (home.0 + dx, home.1 + dy))
            .find(|(x, y)| g.can_place(1, k, *x, *y))
            .unwrap();
        g.add_building(k, 1, x, y, complete)
    }

    /// A unit that's out on something, scouting by hand for one, isn't stopped to be changed
    /// into something else: another of its kind at home is.
    #[test]
    fn a_scout_isnt_changed_into_something_else() {
        let (mut g, mut bots) = drafted("changers", 1, ["v5", "idle"], 5);
        let faction = g.player(1).faction;
        let den = ["den", "lair", "sanctum"].map(|id| put_up(&mut g, id, true))[0];
        (g.players[0].matter_milli, g.players[0].energy_milli) = (3_000_000, 3_000_000);
        g.players[0].supply_cap2 = 200;
        let into = (0..g.units.len()).find(|&u| g.units[u].faction == faction && crate::planner::made_from(&g, u).is_some()).unwrap();
        let from = crate::planner::made_from(&g, into).unwrap();
        let at = g.building_center(g.building(den).unwrap());
        let ids: Vec<u32> = (0..4).map(|n| g.spawn_unit(1, from, Pos::new(at.x, at.y + (3 + n) * TILE))).collect();
        let (b, intel) = (bots[0].builder.as_mut().unwrap(), &bots[0].intel);
        (b.plan.army, b.plan.changes) = (vec![(from, 20)], vec![(from, into, 20)]);
        let changing = |g: &Game| -> Vec<u32> { ids.iter().copied().filter(|&id| g.fighter(id).unwrap().morph.is_some()).collect() };
        b.on_jobs = ids.iter().copied().collect();
        b.change_units(&mut g, intel);
        assert!(changing(&g).is_empty(), "they're all out");
        b.on_jobs = ids[..2].iter().copied().collect();
        b.change_units(&mut g, intel);
        assert!(!changing(&g).is_empty() && changing(&g).iter().all(|id| !ids[..2].contains(id)), "one at home: {:?} of {ids:?}", changing(&g));
    }

    /// A team that starts with more workers than it has supply for, and gets its supply from a
    /// unit, isn't stuck with them: it makes that unit.
    #[test]
    fn a_side_with_more_supply_used_than_there_is_gets_out_of_it() {
        let team = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/teams/swarm.toml")).unwrap();
        let mut m = crate::matches::Setup::new([0, 0], ["v5", "idle"], 80, 4);
        m.custom = [Some(team.clone()), Some(team)];
        let (mut g, mut bots) = m.start().unwrap();
        assert!(g.player(1).supply_used2 > g.player(1).supply_cap2);
        let cap = g.player(1).supply_cap2;
        while g.world.tick < 4 * 60 * TICKS_PER_SECOND as u64 {
            crate::matches::step(&mut g, &mut bots);
        }
        let (pl, b) = (g.player(1), bots[0].builder.as_ref().unwrap());
        let fighters = (0..g.units.len()).filter(|&u| g.units[u].gather.is_empty() && crate::intel::fights(&g, u)).map(|u| g.count_units(1, u)).sum::<usize>();
        assert!(pl.supply_cap2 > cap && b.workers(&g) > 6 && fighters > 3, "supply {}/{}, {} workers, {fighters} fighters", pl.supply_used2 / 2, pl.supply_cap2 / 2, b.workers(&g));
    }

    /// Bot v5 chooses from units that can't fight by themselves only once there's an army worth
    /// `HELPS_FROM` for them to help.
    #[test]
    fn healers_wait_for_an_army_to_heal() {
        let team = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/teams/legion.toml")).unwrap();
        // (Its healer made far too good, so that it's chosen as soon as it may be.)
        let team = team.replacen("health_per_mana = 2.0", "health_per_mana = 40.0", 1).replacen("amount = 6.0", "amount = 60.0", 1);
        let mut m = crate::matches::Setup::new([0, 0], ["v5", "idle"], 80, 4);
        m.custom = [Some(team.clone()), Some(team)];
        let (mut g, mut bots) = m.start().unwrap();
        let (b, intel) = (bots[0].builder.as_mut().unwrap(), &bots[0].intel);
        let soldier = g.world.kind_index("swordsman").unwrap();
        let enough = HELPS_FROM.div_ceil(crate::planner::worth(&g, soldier));
        for (more, waits) in [(enough - 1, true), (1, false)] {
            autorts_sim::fights::place_kind(&mut g, 1, soldier, more, (30, 30));
            for _ in 0..2 * YOUNG {
                b.recompose(&g, intel);
            }
            let c = b.composer.as_ref().unwrap();
            let s = c.search.as_ref().unwrap();
            assert_eq!(c.means.small, waits, "with {more} more");
            let helps: f64 = s.kinds.iter().zip(s.best.as_ref().unwrap()).filter(|k| !crate::intel::fights(&g, *k.0)).map(|k| k.1).sum();
            assert_eq!(helps == 0.0, waits, "with {more} more, {helps:.2} of the army can't fight");
        }
    }

    /// With the first place to make the army going up, bot v5 doesn't put up another till
    /// it's done, or there's the money to fill it as well.
    #[test]
    fn a_place_going_up_counts_as_a_place() {
        let (mut g, bots) = drafted("one_path", 3, ["v5", "idle"], 1);
        let b = bots[0].builder.as_ref().unwrap();
        let den = g.building_kind_index(g.player(1).faction, "den").unwrap();
        let units: Vec<usize> = g.building_kinds[den].trains.iter().copied().filter(|&u| g.units[u].gather.is_empty()).collect();
        assert!(!units.is_empty());
        assert!(!b.places_idle(&g, &units, 0), "none yet, so the first is wanted");
        let id = put_up(&mut g, "den", false);
        let round = units.iter().map(|&u| g.units[u].cost.matter).max().unwrap() as u64 * g.building_kinds[den].slots as u64;
        assert!(b.places_idle(&g, &units, 0));
        assert!(!b.places_idle(&g, &units, g.building_kinds[den].cost.matter as u64 + round), "there's the money for both");
        g.buildings.iter_mut().find(|b| b.id == id).unwrap().complete = true;
        assert!(b.places_idle(&g, &units, 10_000), "one that stands idle isn't short of company");
    }

    /// Bot v5 has places enough once they'd make the whole army in `WHOLE_ARMY_SECONDS`, those
    /// going up and those only listed counted as well; the bots before it never have.
    #[test]
    fn there_are_places_enough_for_the_whole_army() {
        for bot in ["v5", "v4"] {
            let (mut g, mut bots) = drafted("one_path", 3, [bot, "idle"], 1);
            let den = g.building_kind_index(g.player(1).faction, "den").unwrap();
            let u = *g.building_kinds[den].trains.iter().find(|&&u| g.units[u].gather.is_empty()).unwrap();
            let b = bots[0].builder.as_mut().unwrap();
            b.plan.army = vec![(u, 20)];
            b.todo.clear();
            assert!(!b.places_enough(&g, den), "{bot}: the first is always wanted");
            // How many it takes, by hand.
            let army = (g.rules.max_supply * 2.0) as u32 - b.workers(&g) as u32 * g.units[b.plan.worker].supply2;
            let each = WHOLE_ARMY_SECONDS * TICKS_PER_SECOND as u32 * g.building_kinds[den].slots as u32 * g.units[u].supply2;
            let enough = (army * g.units[u].build_ticks as u32).div_ceil(each) as usize;
            assert!((3..40).contains(&enough), "{enough}");
            put_up(&mut g, "den", true);
            put_up(&mut g, "den", false);
            b.todo.extend((3..enough).map(|_| (den, Site::Main)));
            assert!(!b.places_enough(&g, den), "{bot}: one short");
            b.todo.push_back((den, Site::Main));
            assert_eq!(b.places_enough(&g, den), bot == "v5", "{bot}");
        }
    }

    /// At the supply limit bot v5 can say what it could make again, and v4 nothing.
    #[test]
    fn at_the_supply_limit_there_is_an_army_to_come() {
        for (bot, some) in [("v5", true), ("v4", false)] {
            let (mut g, mut bots) = drafted("one_path", 3, [bot, "idle"], 1);
            put_up(&mut g, "den", true);
            put_up(&mut g, "den", true);
            let den = g.building_kind_index(g.player(1).faction, "den").unwrap();
            let u = *g.building_kinds[den].trains.iter().find(|&&u| g.units[u].gather.is_empty()).unwrap();
            let b = bots[0].builder.as_mut().unwrap();
            b.plan.army = vec![(u, 20)];
            let most = (g.rules.max_supply * 2.0) as u32;
            let p = &mut g.players[0];
            (p.matter_milli, p.energy_milli, p.supply_cap2, p.supply_used2) = (3_000_000, 3_000_000, most, most);
            assert_eq!(!b.potential(&g, 20 * TICKS_PER_SECOND).is_empty(), some, "{bot}");
            // (With no army there's none to take the place of; with one there is.)
            assert!(b.remake(&g).is_empty(), "{bot}");
            let id = g.world.kinds[u].id.clone();
            autorts_sim::fights::place(&mut g, 1, &id, 6, (20, 20));
            let b = bots[0].builder.as_ref().unwrap();
            assert!(!b.remake(&g).is_empty(), "{bot}");
        }
    }

    /// Bot v5 takes supply to be short by degrees; the bots before it all at once.
    #[test]
    fn supply_gets_short_by_degrees() {
        for (bot, short) in [("v5", [0, 33, 67, 100]), ("v4", [0, 0, 0, 100])] {
            let (mut g, bots) = drafted("one_path", 3, [bot, "idle"], 1);
            for (share, short) in [20, 30, 60, 80].into_iter().zip(short) {
                g.players[0].supply_used2 = (g.rules.max_supply * 2.0) as u32 * share / 100;
                assert_eq!(bots[0].builder.as_ref().unwrap().supply_short(&g), short, "{bot} at {share}%");
            }
        }
    }

    /// Bot v5 looks for a place for a building once it can pay for it, and not before: a side
    /// that had lost six of a kind looked for all six twice a second, 60 ms of it.
    #[test]
    fn whats_too_dear_isnt_found_a_place() {
        for bot in ["v5", "v4"] {
            let (mut g, mut bots) = drafted("one_path", 3, [bot, "idle"], 1);
            let den = g.building_kind_index(g.player(1).faction, "den").unwrap();
            let (b, intel) = (bots[0].builder.as_mut().unwrap(), &bots[0].intel);
            // (A look draws a number for each ring that it goes round.)
            let drawn = |b: &Builder| format!("{:?}", b.rng);
            let before = drawn(b);
            b.todo = (0..6).map(|_| (den, Site::Main)).collect();
            (g.players[0].matter_milli, g.players[0].energy_milli) = (0, 1_000_000);
            b.build_listed(&mut g, intel, None, 1);
            assert_eq!(drawn(b) == before, bot == "v5", "{bot}");
            assert_eq!(b.todo.len(), 6, "{bot}");
            // With the money for one, one goes up.
            g.players[0].matter_milli = g.building_kinds[den].cost.matter as u64 * 1000;
            b.reserve = Cost::default();
            b.build_listed(&mut g, intel, None, 1);
            assert_eq!(b.todo.len(), 5, "{bot}");
        }
    }

    /// Two sides of Zerg, one with this bot.
    fn zerg(bot: &str, seed: u64) -> (Game, [crate::Bot; 2]) {
        crate::matches::Setup::new([1, 1], [bot, "idle"], seed, 10).start().unwrap()
    }

    /// A research that's short of energy keeps no matter back from bot v5's army: it asks for the
    /// energy, and has what there is of that kept for it if some's being gathered, which stops
    /// nothing that costs none. One that's only short of matter is saved for.
    #[test]
    fn research_short_of_energy_holds_nothing_up() {
        for (bot, energy, keeps) in [("v5", 0, false), ("v4", 0, true), ("v5", 5000, true)] {
            let (mut g, mut bots) = zerg(bot, 3);
            put_up(&mut g, "spawning_pool", true);
            put_up(&mut g, "evolution_chamber", true);
            let zergling = g.unit_kind_index(1, "zergling").unwrap();
            for i in 0..60 {
                g.spawn_unit(1, zergling, Pos::tile_center(20 + i % 10, 20 + i / 10));
            }
            (g.players[0].matter_milli, g.players[0].energy_milli) = (50_000, energy * 1000);
            let b = bots[0].builder.as_mut().unwrap();
            b.plan.army = vec![(zergling, 10)];
            (b.reserve, b.v4.energy_wanted) = (Cost::default(), false);
            b.research(&mut g, Some(SAVE_AT));
            assert_eq!(b.reserve.matter > 0, keeps, "{bot} with {energy} energy");
            assert_eq!(b.v4.energy_wanted, bot == "v5" && energy == 0, "{bot} with {energy} energy");
            if bot == "v5" && energy == 0 {
                assert_eq!(b.reserve.energy, 0, "nobody's gathering any");
                put_up(&mut g, "extractor", true);
                let worker = g.jobs.keys().copied().find(|&id| g.world.unit(id).is_some_and(|u| u.owner == 1)).unwrap();
                g.set_job(worker, Resource::Energy);
                b.research(&mut g, Some(SAVE_AT));
                assert!(b.reserve.energy > 0 && b.reserve.matter == 0 && b.afford(&g, g.units[zergling].cost), "{:?}", b.reserve);
            }
        }
    }

    /// A side that isn't in danger saves for the next building on its list: no unit's made till
    /// that's paid for, however many of them the money would do for.
    #[test]
    fn the_next_building_is_saved_for_before_the_army() {
        let made = |listed: bool| {
            let (mut g, mut bots) = zerg("v5", 3);
            put_up(&mut g, "spawning_pool", true);
            let (zergling, chamber) = (g.unit_kind_index(1, "zergling").unwrap(), g.building_kind_index(1, "evolution_chamber").unwrap());
            for i in 0..4 {
                g.spawn_unit(1, zergling, Pos::tile_center(20 + i, 20));
            }
            g.players[0].supply_cap2 = 400;
            g.players[0].matter_milli = (g.building_kinds[chamber].cost.matter as u64 - 1) * 1000;
            let (b, intel) = (bots[0].builder.as_mut().unwrap(), &bots[0].intel);
            // (With its first base full, so that the hall isn't kept for workers.)
            (b.plan.army, b.plan.max_workers, b.v4.first_base) = (vec![(zergling, 10)], 0, 1);
            b.todo = listed.then_some((chamber, Site::Main)).into_iter().collect();
            // (Its turn comes every twelve ticks.)
            g.world.tick = 12 - b.turn as u64 * 5;
            b.act(&mut g, intel);
            assert!(!b.v4.exposed && b.todo.len() == listed as usize, "{:?} to put up", b.todo.iter().map(|t| &g.building_kinds[t.0].id).collect::<Vec<_>>());
            b.making(&g, zergling)
        };
        assert!(made(true) == 0 && made(false) > 0, "{} with a building to save for, {} without", made(true), made(false));
    }

    /// A building that's been upgraded still stands for what it was, and one being upgraded for
    /// what it'll be: no other's made into that for want of one. (With a Hive up five Hatcheries
    /// were turned into Lairs one after another.) And a side nothing of which costs energy sends nobody for it.
    #[test]
    fn an_upgraded_building_still_counts_as_what_it_was() {
        let play = |file: &str, seed: u64, each: &(dyn Fn(&Game, &Builder) + Sync)| {
            let team = std::fs::read_to_string(format!("{}/../../data/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let mut m = crate::matches::Setup::new([0, 0], ["v5", "v4"], seed, 12);
            m.custom = [Some(team.clone()), Some(team)];
            let (mut g, mut bots) = m.start().unwrap();
            for t in 0..11 * 60 * TICKS_PER_SECOND {
                crate::matches::step(&mut g, &mut bots);
                if t % 12 == 0 {
                    each(&g, bots[0].builder.as_ref().unwrap());
                }
            }
        };
        let once = |g: &Game, b: &Builder| {
            for (k, _) in &b.todo {
                let had = g.buildings.iter().filter(|o| o.owner == 1 && o.complete).any(|o| {
                    let becomes = o.active.iter().filter_map(|a| if let Job::Upgrade { into } = a.job { Some(into) } else { None });
                    becomes.chain((o.kind != *k).then_some(o.kind)).any(|k2| g.building_kinds[k2].counts_as.contains(k))
                });
                assert!(g.building_kinds[*k].upgraded_from.is_none() || !had, "a {} is wanted at {} s with what was one up", g.building_kinds[*k].id, g.world.tick / 24);
            }
        };
        let nobody = |g: &Game, b: &Builder| assert_eq!(b.energy_demand(g), 0, "at {} s", g.world.tick / 24);
        std::thread::scope(|s| {
            for seed in [921, 922, 3041] {
                s.spawn(move || play("templates/examples/brood_war_zerg.toml", seed, &once));
            }
            s.spawn(|| play("teams/titans.toml", 915, &nobody));
        });
    }

    /// A Hatchery being made into a Lair counts as one from when it's asked for.
    #[test]
    fn an_upgrade_under_way_counts_as_what_its_for() {
        let team = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/templates/examples/brood_war_zerg.toml")).unwrap();
        for bot in ["v5", "v4"] {
            let mut m = crate::matches::Setup::new([0, 0], [bot, "idle"], 3, 5);
            m.custom = [Some(team.clone()), Some(team.clone())];
            let (mut g, bots) = m.start().unwrap();
            put_up(&mut g, "spawning_pool", true);
            (g.players[0].matter_milli, g.players[0].energy_milli) = (1_000_000, 1_000_000);
            let (b, lair) = (bots[0].builder.as_ref().unwrap(), g.building_kind_index(g.player(1).faction, "lair").unwrap());
            assert!(!b.up_or_to_come(&g).contains(&lair), "{bot}");
            let (hall, can) = b.upgrade_site(&g, lair).unwrap();
            assert!(can.is_ok(), "{can:?}");
            g.queue_upgrade(hall, lair).unwrap();
            assert_eq!(b.up_or_to_come(&g).contains(&lair), bot == "v5", "{bot}");
        }
    }

    /// Zerg puts up what makes its first fighters before a building that only researches: money
    /// in the bank isn't an army to improve.
    #[test]
    fn research_waits_for_something_to_improve() {
        let first = |bot: &str| {
            let (mut g, mut bots) = crate::matches::Setup::new([1, 1], [bot, "idle"], 3700, 10).start().unwrap();
            let (pool, chamber) = (g.building_kind_index(1, "spawning_pool").unwrap(), g.building_kind_index(1, "evolution_chamber").unwrap());
            for _ in 0..5 * 60 * TICKS_PER_SECOND {
                crate::matches::step(&mut g, &mut bots);
                if let Some(b) = g.buildings.iter().find(|b| b.owner == 1 && [pool, chamber].contains(&b.kind)) {
                    return b.kind == pool;
                }
            }
            panic!("{bot} puts up neither");
        };
        assert!(first("v5"));
        assert!(!first("v4"), "v4 plays as it always has");
    }

    /// Places that'll be making units before more supply could be there are allowed for by bot
    /// v5: v4 stood at the limit just as they were done.
    #[test]
    fn supply_allows_for_places_about_to_be_done() {
        for bot in ["v5", "v4"] {
            let (mut g, mut bots) = drafted("one_path", 3, [bot, "idle"], 1);
            let den = g.building_kind_index(g.player(1).faction, "den").unwrap();
            let u = *g.building_kinds[den].trains.iter().find(|&&u| g.units[u].gather.is_empty()).unwrap();
            let (b, intel) = (bots[0].builder.as_mut().unwrap(), &bots[0].intel);
            b.plan.army = vec![(u, 20)];
            b.v4.gathered = [(0, 0), (1000, 1_000_000_000)].into();
            g.players[0].matter_milli = 0;
            // (With nothing in the bank, what it wants it sets the cost aside for.)
            let mut wants = |g: &mut Game| {
                b.reserve = Cost::default();
                b.supply4(g, intel);
                b.reserve.matter > 0
            };
            let cap = (0..400).find(|&cap| {
                g.players[0].supply_cap2 = cap;
                !wants(&mut g)
            });
            assert!(cap.is_some_and(|c| c > 0), "{bot}: enough at some point");
            for left in [1_000_000, 1] {
                let at = put_up(&mut g, "den", false);
                g.buildings.iter_mut().find(|b| b.id == at).unwrap().build_ticks_left = left;
                g.players[0].supply_cap2 = cap.unwrap();
                assert_eq!(wants(&mut g), bot == "v5" && left == 1, "{bot}, a den with {left} ticks to go");
            }
        }
    }

    /// Zerg makes everything it has at its Hatcheries. With Zerglings enough and Hydralisks still
    /// to come it wants more of those as much as ever: by four minutes there are three at least,
    /// with those on their way, where it had stopped at two.
    #[test]
    fn a_place_for_what_comes_next_isnt_one_too_many() {
        let halls: Vec<usize> = std::thread::scope(|scope| {
            let all: Vec<_> = (800..804)
                .map(|seed| {
                    scope.spawn(move || {
                        let (mut g, mut bots) = crate::matches::Setup::new([1, 1], ["v5", "v4"], seed, 10).start().unwrap();
                        for _ in 0..4 * 60 * TICKS_PER_SECOND {
                            crate::matches::step(&mut g, &mut bots);
                        }
                        let hall = bots[0].builder.as_ref().unwrap().plan.hall.unwrap();
                        g.buildings.iter().filter(|b| b.owner == 1 && b.kind == hall).count()
                    })
                })
                .collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(halls.iter().all(|&n| n >= 3), "{halls:?}");
    }

    /// With most of its workers killed under a big army, bot v5 makes more, whatever's in the
    /// bank: only one with at least half as many as it can use stops there.
    #[test]
    fn workers_lost_under_a_big_army_are_made_again() {
        for bot in ["v5", "v4"] {
            let (mut g, mut bots) = drafted("one_path", 3, [bot, "idle"], 5);
            let den = g.building_kind_index(g.player(1).faction, "den").unwrap();
            put_up(&mut g, "den", true);
            let u = *g.building_kinds[den].trains.iter().find(|&&u| g.units[u].gather.is_empty()).unwrap();
            let id = g.world.kinds[u].id.clone();
            let most = (g.rules.max_supply * 2.0) as u32;
            let many = most * 4 / 5 / g.units[u].supply2;
            autorts_sim::fights::place(&mut g, 1, &id, many, (30, 30));
            let workers = |g: &Game| g.world.units.iter().filter(|u| u.owner == 1 && !g.units[u.kind].gather.is_empty()).count();
            let had = workers(&g);
            for _ in 0..90 * TICKS_PER_SECOND {
                g.players[0].supply_cap2 = most;
                g.players[0].matter_milli = g.players[0].matter_milli.max(3_000_000);
                crate::matches::step(&mut g, &mut bots);
            }
            assert!(g.player(1).supply_used2 * 4 >= most * 3, "{bot}: an army of three quarters of the limit");
            assert!(workers(&g) > had, "{bot}: {had} workers, and {} after a minute and a half", workers(&g));
        }
    }

    /// Where the Hall trains every card, neither side's counts as making any till there's a den
    /// to open them up. (Else whoever's drafted that is taken to be all in from the start.)
    #[test]
    fn a_hall_counts_for_what_it_can_make_yet() {
        let (g, mut bots) = drafted("one_hall", 3, ["v5", "idle"], 1);
        let hall = g.buildings.iter().find(|b| b.owner == 2).unwrap();
        let den = g.building_kind_index(g.player(2).faction, "den").unwrap();
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &mut bots[0].intel);
        for (id, kind, makes) in [(hall.id, hall.kind, false), (u32::MAX, den, true)] {
            intel.known.insert(id, crate::intel::Known { kind, x: hall.x, y: hall.y, ready_at: 0 });
            t.tally(&g, intel, false, 4);
            assert_eq!((t.places_made.0, t.places_made.1 > 0), (0, makes), "with a den: {makes}");
        }
    }

    /// Attacked before it has a fighter, bot v5 calls for nothing that isn't for making one:
    /// bot v4, and v5 till 2026-12-22, had the second tier's building on the list while the
    /// first was still going up.
    #[test]
    fn a_rush_is_answered_with_fighters_before_better_buildings() {
        for (setup, seed) in [("one_path", 5), ("two_paths", 6), ("changers", 7)] {
            let (mut g, mut bots) = drafted(setup, seed, ["v5", "rush"], 5);
            let fighters = |g: &Game| g.world.units.iter().filter(|u| u.owner == 1 && g.units[u.kind].gather.is_empty()).count();
            // (Buildings that need another first, there or called for.)
            let better = |g: &Game, b: &Builder| {
                let needs = |k: usize| !g.building_kinds[k].requires.is_empty();
                g.buildings.iter().filter(|b| b.owner == 1 && needs(b.kind)).count() + (0..g.building_kinds.len()).filter(|&k| needs(k)).map(|k| b.pending(g, k)).sum::<usize>() + b.todo.iter().filter(|t| needs(t.0)).count()
            };
            let mut before = None;
            while g.world.tick < 240 * TICKS_PER_SECOND as u64 && fighters(&g) == 0 {
                crate::matches::step(&mut g, &mut bots);
                let b = bots[0].builder.as_ref().unwrap();
                let now = better(&g, b);
                before = if b.v4.exposed { Some(before.unwrap_or(now)) } else { before.map(|_| now) };
                assert!(before.is_none_or(|n| now <= n), "{setup}: a better building at {} s, and nothing to fight with", g.world.tick / TICKS_PER_SECOND as u64);
            }
            assert!(before.is_some() && fighters(&g) > 0, "{setup}");
        }
    }
}
