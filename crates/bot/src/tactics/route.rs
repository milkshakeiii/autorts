//! A careful way across the map: one that keeps clear of the enemy.
//!
//! An order to walk somewhere takes the shortest way there, past the enemy's army and under
//! its towers if that's where the shortest way goes. A raid or a scout is a few units that
//! mustn't meet either. Here a way's worked out over the unit's own ground (or the air) with
//! what could hit it counted as so much farther to go, so it goes round when going round isn't
//! too far, and through at the edge when there's no other way.
//!
//! It's a flow field, from everywhere to the one place, so a unit that has been driven off its
//! way is still on one. It's walked a stretch at a time, each an ordinary order to a place some
//! tiles on: `Tactics::walk_to`, called once a second for as long as somebody's going. The way's
//! worked out again now and then, as more is known, and oftener with the enemy about.
//!
//! One takes a quarter to a half of a millisecond on the game's maps (2026-12-22), and no more
//! than one is worked out in a tick (`Tactics::find_a_way`), however many are wanted: each waits
//! its turn.

use super::*;

/// The most that danger adds to a tile, in the field's tenths of a tile: thirty tiles' walk.
const WORST: u32 = 300;
/// What each remembered enemy that could hit it adds, each building that shoots, and each of the
/// enemy's other buildings (there may be more there than has been seen).
const A_FIGHTER: u32 = 40;
const A_TOWER: u32 = 80;
const A_BUILDING: u32 = 6;
/// An enemy out of sight counts where it was last seen for so long, in seconds.
const REMEMBERED: u64 = 30;
/// A scout goes by where they were for longer: an army that's waiting somewhere waits there for
/// minutes, and nobody's looked since. And it keeps clear of where another died
/// (`eyes::Lookout::graves`), as of so many fighters.
const REMEMBERED_BY_SCOUTS: u64 = 75;
const A_GRAVE: u32 = 2 * A_FIGHTER;
/// Danger isn't counted this near the place a walk leaves out (`Tactics::walk_to`), in tiles.
const QUIET: i64 = 7;
/// How long a stretch is, in tiles, and how near its end the next one's begun.
const STRETCH: usize = 14;
const NEXT_AT: i64 = 5;
/// How long a way will do, in seconds: with none of the enemy's fighters about, and with some.
const GOOD_FOR: u64 = 8;
const GOOD_FOR_NEAR: u64 = 2;
/// And a raid's with some in sight that could be on it soon, in ticks, and how near that is, in
/// tiles. (A raid's led four times a second then. Seconds late, they ran into whoever they met.)
const GOOD_FOR_CLOSE: u64 = 12;
const CLOSE: i64 = 13;

/// A careful way to one place.
#[derive(Clone, Debug)]
pub(super) struct Way {
    layer: usize,
    goal: Pos,
    /// What it costs to get there from each tile, ten to a tile and more for danger.
    field: Vec<u32>,
    /// How much of a tile's cost is danger.
    danger: Vec<u32>,
    made: u64,
}

/// A walk that's under way.
#[derive(Clone, Debug)]
struct Walk {
    way: Option<Way>,
    /// Where it was last sent, and by the way made when.
    sent: Option<(Pos, u64)>,
}

/// A way that's wanted.
#[derive(Clone, Debug)]
struct Wanted {
    who: (Job, u32),
    /// The kind it's for, and the speed of the slowest who'll walk it.
    kind: usize,
    slowest: i64,
    goal: Pos,
    quiet: Option<Pos>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Ways {
    walks: BTreeMap<(Job, u32), Walk>,
    /// First come, first served.
    wanted: std::collections::VecDeque<Wanted>,
}

/// How a walk is going (`Tactics::walk_to`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Going {
    There,
    OnTheWay,
    /// Its way's still to be worked out: next second it's off.
    Waiting,
    /// There's no way there.
    NoWay,
}

impl Way {
    /// What could hit a kind of unit, and how badly it wants to keep clear of it, for each
    /// tile; and the cheapest way to `goal` from everywhere with that in it.
    ///
    /// An enemy's reach is its range and three tiles, or six if it could catch whoever's
    /// walking. A tower's is its range and two tiles. (Range is from edge to edge, and a wide
    /// flyer's a tile across each way.)
    pub(super) fn careful(g: &Game, intel: &Intel, kind: usize, slowest: i64, goal: Pos, quiet: Option<Pos>) -> Way {
        Way::wary(g, intel, kind, slowest, goal, quiet, REMEMBERED, &[])
    }

    /// The same for a scout, which has a longer memory and `graves` to keep clear of.
    pub(super) fn for_a_scout(g: &Game, intel: &Intel, kind: usize, goal: Pos, graves: &[(Pos, i64)]) -> Way {
        Way::wary(g, intel, kind, g.world.kinds[kind].speed as i64, goal, None, REMEMBERED_BY_SCOUTS, graves)
    }

    /// With enemies out of sight counted for so many seconds, and some places to keep clear of
    /// besides.
    #[allow(clippy::too_many_arguments)]
    fn wary(g: &Game, intel: &Intel, kind: usize, slowest: i64, goal: Pos, quiet: Option<Pos>, remembered: u64, shun: &[(Pos, i64)]) -> Way {
        let tick = g.world.tick;
        let flies = g.combat_kinds[kind].flies;
        let n = g.world.kinds[kind].layer;
        let layer = &g.world.layers[n];
        let wide = g.world.kinds[kind].radius as i64;
        let reach = |attacks: &[autorts_sim::combat::AttackRules]| attacks.iter().filter(|a| a.hits(flies)).map(|a| a.range + wide).max();
        let mut danger = vec![0u32; (layer.w * layer.h) as usize];
        let mut raise = |at: Pos, r: i64, by: u32| {
            let (cx, cy) = at.tile();
            let t = (r / T) as i32 + 1;
            for y in (cy - t).max(0)..=(cy + t).min(layer.h - 1) {
                for x in (cx - t).max(0)..=(cx + t).min(layer.w - 1) {
                    let c = Pos::tile_center(x, y);
                    if c.dist2(at) <= r * r && quiet.is_none_or(|q| c.dist2(q) > (QUIET * T).pow(2)) {
                        let d = &mut danger[(y * layer.w + x) as usize];
                        *d = (*d + by).min(WORST);
                    }
                }
            }
        };
        for m in intel.roster().filter(|m| m.placed && m.tick + remembered * TICKS_PER_SECOND as u64 >= tick) {
            if let Some(r) = reach(&g.combat_kinds[m.kind].attacks) {
                let faster = g.world.kinds[m.kind].speed as i64 * 105 > slowest * 100;
                raise(m.pos, r + g.world.kinds[m.kind].radius as i64 + if faster { 6 * T } else { 3 * T }, A_FIGHTER);
            }
        }
        for k in intel.known.values() {
            let bk = &g.building_kinds[k.kind];
            let at = Pos::new(k.x * TILE + bk.w * TILE / 2, k.y * TILE + bk.h * TILE / 2);
            raise(at, 9 * T, A_BUILDING);
            if let Some(r) = reach(&g.building_combat[k.kind].attacks) {
                raise(at, r + bk.w.max(bk.h) as i64 * T / 2 + 2 * T, A_TOWER);
            }
        }
        for &(at, r) in shun {
            raise(at, r, A_GRAVE);
        }
        Way::over(g, n, goal, danger, intel.home)
    }

    /// The cheapest way to a place from everywhere over one layer of ground, with so much added
    /// to each tile (no more than `WORST`).
    pub(super) fn over(g: &Game, n: usize, goal: Pos, danger: Vec<u32>, home: Pos) -> Way {
        let layer = &g.world.layers[n];
        // From the goal outward, the cheapest first: a ring of lists, one for each cost there
        // can be at once, as `flow_field` has it.
        // (A climber's jump costs more than a step.)
        const RING: usize = WORST as usize + autorts_sim::terrain::RING_WITH_JUMPS;
        let mut field = vec![u32::MAX; danger.len()];
        let mut ring: Vec<Vec<u32>> = vec![Vec::new(); RING];
        let steps = layer.steps();
        let on = NEIGHBOURS.map(|(dx, dy, _)| dy * layer.w + dx);
        let mut waiting = 0usize;
        if let Some((x, y)) = layer.open_near_of(goal, &[], Some(home)) {
            field[(y * layer.w + x) as usize] = 0;
            ring[0].push((y * layer.w + x) as u32);
            waiting = 1;
        }
        let mut d = 0u32;
        while waiting > 0 {
            // (A step on from here costs 10 at least and less than a turn of the ring: never
            // this list again.)
            for tile in std::mem::take(&mut ring[d as usize % RING]) {
                waiting -= 1;
                if field[tile as usize] != d {
                    continue;
                }
                let allowed = steps[tile as usize];
                for (k, &(_, _, c)) in NEIGHBOURS.iter().enumerate() {
                    if allowed & (1 << k) == 0 {
                        continue;
                    }
                    let next = (tile as i32 + on[k]) as usize;
                    let cost = d + c + danger[next];
                    if cost < field[next] {
                        field[next] = cost;
                        ring[cost as usize % RING].push(next as u32);
                        waiting += 1;
                    }
                }
                for hop in layer.hops_from(tile as i32 % layer.w, tile as i32 / layer.w) {
                    let next = (hop.to.1 * layer.w + hop.to.0) as usize;
                    let cost = d + hop.cost() + danger[next];
                    if cost < field[next] {
                        field[next] = cost;
                        ring[cost as usize % RING].push(next as u32);
                        waiting += 1;
                    }
                }
            }
            d += 1;
        }
        Way { layer: n, goal, field, danger, made: g.world.tick }
    }

    /// The next tile of it from one: the next step, or over a cliff for a climber.
    fn next(&self, layer: &Layer, (x, y): (i32, i32), home: Pos) -> Option<(i32, i32)> {
        let danger = self.danger[(y * layer.w + x) as usize];
        autorts_sim::terrain::onward(layer, &self.field, x, y, &[home], danger).map(|n| n.tile())
    }

    /// The tile it's walked from at a place.
    fn from(&self, g: &Game, intel: &Intel, at: Pos) -> Option<(i32, i32)> {
        g.world.layers[self.layer].open_near_of(at, &[], Some(intel.home))
    }

    /// How far it is from a place, danger and all, ten to a tile: `None` with no way there. (Two
    /// places to go to can be told apart by it: of two as far, the one with less in the way.)
    pub(super) fn cost(&self, g: &Game, intel: &Intel, at: Pos) -> Option<u32> {
        let (x, y) = self.from(g, intel, at)?;
        Some(self.field[(y * g.world.layers[self.layer].w + x) as usize]).filter(|&c| c != u32::MAX)
    }

    /// The tiles it goes over from a place, the first `most` of them: the place's own first.
    pub(super) fn tiles(&self, g: &Game, intel: &Intel, at: Pos, most: usize) -> Vec<(i32, i32)> {
        let layer = &g.world.layers[self.layer];
        let Some((mut x, mut y)) = self.from(g, intel, at).filter(|&(x, y)| self.field[(y * layer.w + x) as usize] != u32::MAX) else { return Vec::new() };
        let mut out = vec![(x, y)];
        while out.len() < most
            && let Some(next) = self.next(layer, (x, y), intel.home)
        {
            (x, y) = next;
            out.push(next);
        }
        out
    }

    /// The end of the next stretch of it from a place: so many tiles on, or fewer, but not
    /// under `least`, where the way bends round something. (An order's walked the shortest way
    /// there, which would cut the corner the way is there to go round.) `None` with no way there.
    pub(super) fn stretch(&self, g: &Game, intel: &Intel, at: Pos, least: usize, tiles: usize) -> Option<Pos> {
        let layer = &g.world.layers[self.layer];
        let (mut x, mut y) = self.from(g, intel, at)?;
        let danger = |x: i32, y: i32| self.danger[(y * layer.w + x) as usize];
        let left = |x: i32, y: i32| self.field[(y * layer.w + x) as usize];
        let whole = left(x, y);
        if whole == u32::MAX {
            return None;
        }
        let mut end = Pos::tile_center(x, y);
        for n in 0..tiles.max(least) {
            let Some(next) = self.next(layer, (x, y), intel.home) else { break };
            (x, y) = next;
            let to = Pos::tile_center(x, y);
            // Straight there costs no more than the way does, or hardly. (By the worst there's
            // been on the way so far, those who'd come a little into a tower's reach went
            // straight on through it, 2026-12-22.)
            let steps = (at.dist(to) * 2 / T).max(1);
            let straight: i64 = (1..=steps)
                .map(|i| {
                    let p = Pos::new(at.x + ((to.x - at.x) as i64 * i / steps) as i32, at.y + ((to.y - at.y) as i64 * i / steps) as i32);
                    let (px, py) = intel.tile_of(p);
                    10 + danger(px.clamp(0, layer.w - 1), py.clamp(0, layer.h - 1)) as i64
                })
                .sum();
            if n >= least && straight * at.dist(to) / (T * steps) > (whole - left(x, y)) as i64 * 11 / 10 + 10 {
                break;
            }
            end = to;
        }
        Some(end)
    }
}

impl Tactics {
    /// Keeps some units going to a place by a careful way: call it once a second for as long as
    /// they're on their way. `who` is whose walk it is, the job and a number to tell it from
    /// others of that job: `(Job::Scout, its id)`, `(Job::Raid(n), 0)`. Several units walk as
    /// one, by the way of the widest of them, so they should all walk or all fly.
    ///
    /// They're ordered to move, a stretch at a time, and only when it's time for the next: in
    /// between they can be given other orders, and `walk_to` picks them up from wherever they
    /// are if they've stopped. Danger isn't counted near `quiet`: where they're going, as a
    /// rule, whose dangers were weighed when it was chosen.
    ///
    /// The first second it's `Waiting`, with nothing ordered yet. After `There` or `NoWay`, or
    /// when whoever it was has something else to do, call `end_walk`.
    pub(super) fn walk_to(&mut self, g: &mut Game, intel: &Intel, who: (Job, u32), ids: &[u32], to: Pos, quiet: Option<Pos>) -> Going {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        let Some(at) = self.anchor(g, ids) else { return Going::NoWay };
        if at.dist(to) < 2 * T {
            return Going::There;
        }
        let kinds: BTreeSet<usize> = ids.iter().filter_map(|&id| g.world.unit(id)).map(|u| u.kind).collect();
        let kind = kinds.iter().copied().max_by_key(|&k| (g.world.kinds[k].radius, k)).unwrap();
        let slowest = kinds.iter().map(|&k| g.world.kinds[k].speed as i64).min().unwrap();
        let near = intel.roster().any(|m| m.placed && m.tick + 10 * sec >= tick && m.pos.dist(at) < 20 * T);
        let close = matches!(who.0, Job::Raid(_)) && intel.seen.iter().any(|s| intel.power[s.kind] > 0 && !self.kinds[s.kind].worker && s.pos.dist(at) < CLOSE * T);
        let good_for = if close { GOOD_FOR_CLOSE } else if near { GOOD_FOR_NEAR * sec } else { GOOD_FOR * sec };
        let walk = self.ways.walks.entry(who).or_insert(Walk { way: None, sent: None });
        if walk.way.as_ref().is_some_and(|w| w.goal.dist(to) > T || w.layer != g.world.kinds[kind].layer) {
            *walk = Walk { way: None, sent: None };
        }
        if walk.way.as_ref().is_none_or(|w| tick >= w.made + good_for) {
            match self.ways.wanted.iter_mut().find(|w| w.who == who) {
                Some(w) => (w.kind, w.slowest, w.goal, w.quiet) = (kind, slowest, to, quiet),
                None => self.ways.wanted.push_back(Wanted { who, kind, slowest, goal: to, quiet }),
            }
        }
        let Some(way) = &walk.way else { return Going::Waiting };
        // (As near as it can be got to: the place may be a building's.)
        if way.cost(g, intel, at).is_some_and(|c| c < 20) {
            return Going::There;
        }
        let still: Vec<u32> = ids.iter().copied().filter(|&id| g.world.unit(id).is_some_and(|u| !u.is_moving())).collect();
        let due = walk.sent.is_none_or(|(end, by)| by != way.made || at.dist(end) < NEXT_AT * T);
        if !due && still.is_empty() {
            return Going::OnTheWay;
        }
        // (A group's there once it's near enough for all of it to stand about the place
        // (`World::order_move`): a stretch has to be longer than that by what they walk till
        // they're next asked after. A pair of wide flyers stood at the bend round a tower for
        // good, 2026-12-22.)
        let abreast = (1..).find(|n| n * n >= ids.len()).unwrap() as i64;
        let least = ((g.world.kinds[kind].radius as i64 + T / 8) * abreast + slowest * sec as i64) / T + 1;
        let Some(mut end) = way.stretch(g, intel, at, least as usize, STRETCH) else { return Going::NoWay };
        // (The last stretch goes to the place itself.)
        if end.dist(to) < 3 * T / 2 {
            end = to;
        }
        // (A new way that goes the same way on is no reason for new orders to who's walking.)
        if let Some((was, by)) = &mut walk.sent
            && still.is_empty()
            && was.dist(end) < 2 * T
        {
            *by = way.made;
            return Going::OnTheWay;
        }
        walk.sent = Some((end, way.made));
        order_to(g, self.home, ids, end, false);
        Going::OnTheWay
    }

    /// How far a walk still has to go from a place, danger and all, ten to a tile: `None` till
    /// its way's worked out, and with no way there.
    pub(super) fn way_left(&self, g: &Game, intel: &Intel, who: (Job, u32), at: Pos) -> Option<u32> {
        self.ways.walks.get(&who)?.way.as_ref()?.cost(g, intel, at)
    }

    /// A walk's over, or its walkers have something else to do.
    pub(super) fn end_walk(&mut self, who: (Job, u32)) {
        self.ways.walks.remove(&who);
        self.ways.wanted.retain(|w| w.who != who);
    }

    /// Works out one of the ways that are wanted, if any is: every tick. Whose it was, for who
    /// can't wait for their next second to set off on it.
    pub(super) fn find_a_way(&mut self, g: &Game, intel: &Intel) -> Option<(Job, u32)> {
        while let Some(w) = self.ways.wanted.pop_front() {
            // (The walk may be over.)
            if let Some(walk) = self.ways.walks.get_mut(&w.who) {
                walk.way = Some(match w.who.0 {
                    Job::Scout | Job::Watch => Way::for_a_scout(g, intel, w.kind, w.goal, &self.lookout.shunned()),
                    _ => Way::careful(g, intel, w.kind, w.slowest, w.goal, w.quiet),
                });
                return Some(w.who);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    /// A careful way goes round a tower that the straight way goes under, a stretch at a time,
    /// and no stretch cuts the corner it goes round; and it's the same way, turned round, from
    /// the other end of the map.
    #[test]
    fn a_careful_way_goes_round_a_tower() {
        for map in EVEN {
            let (g, mut bots, twin) = begun(map, [Terran, Terran]);
            let homes = [bots[0].intel.home, bots[1].intel.home];
            for name in ["marine", "wraith"] {
                let k = kind(&g, name);
                let speed = g.world.kinds[k].speed as i64;
                let flies = g.combat_kinds[k].flies;
                let layer = &g.world.layers[g.world.kinds[k].layer];
                // (Many a way's as short as another over open ground: each takes the other's twin.)
                for across in -9..=9 {
                    let to = off(homes[1], homes[0], 12, across);
                    let ends = [(0, to), (1, twin(to))].map(|(i, to)| {
                        let way = Way::careful(&g, &bots[i].intel, k, speed, to, None);
                        let end = way.stretch(&g, &bots[i].intel, off(homes[i], homes[1 - i], 6, 0), 3, STRETCH).unwrap();
                        if i == 0 { end } else { twin(end) }
                    });
                    assert_eq!(ends[0], ends[1], "{map}: {name}, to {across} across");
                }
                // The way there with nothing known, and a tower in the middle of it.
                let walked = |b: &crate::Bot, from: Pos, to: Pos| -> Vec<Pos> {
                    let way = Way::careful(&g, &b.intel, k, speed, to, None);
                    let mut at = from;
                    let mut ends = vec![from];
                    while at.dist(to) > 2 * T && ends.len() < 60 {
                        at = way.stretch(&g, &b.intel, at, 3, STRETCH).unwrap();
                        ends.push(at);
                    }
                    assert!(ends.len() < 60, "{map}: {name}: it gets there");
                    ends
                };
                bots.iter_mut().for_each(|b| b.intel.known.clear());
                let homes = [homes[0], off(homes[1], homes[0], 9, 0)];
                let back = [twin(homes[1]), twin(homes[0])];
                let clear = walked(&bots[0], homes[0], homes[1]);
                let tower = (0..g.building_kinds.len()).find(|&b| g.building_combat[b].attacks.iter().any(|a| a.hits(flies))).unwrap();
                let reach = g.building_combat[tower].attacks.iter().filter(|a| a.hits(flies)).map(|a| a.range).max().unwrap();
                let (tw, th) = (g.building_kinds[tower].w, g.building_kinds[tower].h);
                // (On the way, a third of it from home: the middle's its own twin.)
                let (x, y) = clear[clear.len() / 3].tile();
                let twin_tile = { let p = twin(Pos::new((x + tw) * TILE, (y + th) * TILE)); (p.x / TILE, if twin(homes[0]).y == homes[0].y { y } else { p.y / TILE }) };
                let known = |(x, y): (i32, i32)| crate::intel::Known { kind: tower, x, y, ready_at: 0 };
                bots[0].intel.known.insert(9999, known((x, y)));
                bots[1].intel.known.insert(9999, known(twin_tile));
                let middle = Pos::new(x * TILE + tw * TILE / 2, y * TILE + th * TILE / 2);
                let (ours, theirs) = (walked(&bots[0], homes[0], homes[1]), walked(&bots[1], back[1], back[0]));
                assert_eq!(ours.iter().skip(1).map(|&p| twin(p)).collect::<Vec<_>>(), theirs.into_iter().skip(1).collect::<Vec<_>>(), "{map}: {name}: the same way from both ends");
                // How near it's walked, by the way an order's walked between the ends.
                let nearest = |ends: &[Pos]| -> i64 {
                    let mut near = i64::MAX;
                    for w in ends.windows(2) {
                        let Some(goal) = layer.open_near(w[1], &[]) else { continue };
                        let field = flow_field(layer, goal);
                        let Some((mut x, mut y)) = layer.open_near(w[0], &[]) else { continue };
                        while let Some(n) = autorts_sim::terrain::downhill(layer, &field, x, y) {
                            (x, y) = n;
                            near = near.min(Pos::tile_center(x, y).dist(middle));
                        }
                    }
                    near
                };
                assert!(nearest(&clear) < reach, "{map}: {name}: the short way goes under it: {} of {reach}", nearest(&clear));
                assert!(nearest(&ours) > reach, "{map}: {name}: the careful way doesn't: {} of {reach}", nearest(&ours));
            }
        }
    }

    /// A unit walked by one gets there, with the ways worked out one a tick; and it's told once
    /// it's there, and once there's no way.
    #[test]
    fn a_walk_gets_there_one_way_a_tick() {
        let (mut g, mut bots, _) = begun("causeways", [Terran, Terran]);
        let k = kind(&g, "vulture");
        let (home, to) = (bots[0].intel.home, bots[1].intel.home);
        let ids: Vec<u32> = (0..3).map(|i| g.spawn_unit(1, k, Pos::new(home.x + i * TILE, home.y + 5 * TILE))).collect();
        let to = off(to, home, 12, 0);
        let b = &mut bots[0];
        let t = b.tactics.as_mut().unwrap();
        let walk = (Job::Raid(7), 0);
        let mut said = Vec::new();
        for n in 0..120 * TICKS_PER_SECOND {
            if n % TICKS_PER_SECOND == 0 {
                b.intel.update(&g);
                // (Two more ways wanted at once, for walks of their own: each waits its turn.)
                if n == 0 {
                    for i in 1..3 {
                        t.walk_to(&mut g, &b.intel, (Job::Scout, i), &ids[..1], home, None);
                    }
                }
                let how = t.walk_to(&mut g, &b.intel, walk, &ids, to, Some(to));
                if said.last() != Some(&how) {
                    said.push(how);
                }
                if how == Going::There {
                    break;
                }
            }
            let before = t.ways.wanted.len();
            t.find_a_way(&g, &b.intel);
            assert!(before.saturating_sub(t.ways.wanted.len()) <= 1, "one a tick");
            g.step();
        }
        assert_eq!(said, vec![Going::Waiting, Going::OnTheWay, Going::There]);
        t.end_walk(walk);
        assert!(!t.ways.walks.contains_key(&walk));
    }
}
