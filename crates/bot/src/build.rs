//! The build layer: runs a side's economy and makes its army.
//!
//! What a side is made of comes from its plan, worked out from the faction's data (`planner`).
//! What's put up and made, and when, is decided twice a second as the match goes (`economy`), and
//! the army is chosen all along to suit the enemy's (`planner::Composer`). What both of those
//! need is here: what there is and what's on its way, where a building goes, what's trained and
//! what's researched.
//!
//! `rush` is a script for tests, which does none of that.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use autorts_sim::data::{Cost, Resource};
use autorts_sim::game::{Game, Job, Refusal, Task, dist_to_rect};
use autorts_sim::map::Tile;
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{FAR, Pos, TILE, field_at, flow_field};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::intel::Intel;

mod economy;
pub mod rush;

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

/// How many of a reaction's building to put up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    One,
    PerBase,
}

/// What a side makes and what it makes it with. Units and buildings are kinds (indices
/// into the game's lists), so a plan belongs to one faction of one game.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub worker: usize,
    /// The building that gives the most supply for its cost, and the unit that does.
    pub supply_building: Option<usize>,
    pub supply_unit: Option<usize>,
    /// The army: unit kinds and their shares (of supply). It's chosen again as the match goes.
    pub army: Vec<(usize, u32)>,
    /// How much of a unit's share there is for others it turns into: from, into, share (see
    /// `planner::split_changes`).
    pub changes: Vec<(usize, usize, u32)>,
    /// The building that stands on energy nodes, and the main building.
    pub energy_building: Option<usize>,
    pub hall: Option<usize>,
    /// Buildings to add once the enemy shows a unit that can turn invisible.
    pub detection: Vec<(usize, Count)>,
    /// A building that shoots, to add when the enemy's army is ahead.
    pub defense: Option<usize>,
}

/// Whether the enemy could be making fighters, from what's been seen of its
/// buildings (and the main building it started with): some unit of its that
/// fights has a building that trains it and everything it requires.
pub fn enemy_can_fight(g: &Game, intel: &Intel) -> bool {
    let faction = g.player(intel.enemy).faction;
    let seen = |b: usize| intel.buildings_seen.contains(&b) || (g.building_kinds[b].faction == faction && g.building_kinds[b].start_count > 0);
    (0..g.units.len()).any(|u| {
        g.units[u].faction == faction
            && g.units[u].gather.is_empty()
            && crate::intel::fights(g, u)
            && g.units[u].requires.iter().all(|&r| seen(r))
            && (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&u) && seen(b))
    })
}

/// For choosing the army by trying mixes (`planner::mixes`): till it's seen this many trials it
/// asks for a few at a time, and after that for one a second.
const YOUNG: usize = 40;
/// How much of what's in the bank, of each of matter and energy, is counted as for the army.
const BANK_COUNTS: u64 = 1000;
/// The least there'll be to spend on it over three minutes. (Early on what comes in is little,
/// but it soon gets to be more. With 3,000 the first units a side was after were as like as not
/// its dearest, with three buildings to come before them. With this it won 51.8 +-1.8% of 224
/// matches against that: no worse, and it looks more sensible. 2026-12-23.)
const LEAST_SPENT: f64 = 1000.0;
/// How soon what's in the bank ought to be spent, in choosing what to make next.
const SOON_SECONDS: u32 = 45;
/// How much of an army there has to be before it has units that can't fight by themselves: half
/// the smallest that mixes are tried at. (A healer's a lot for a few soldiers to go without, and
/// so are the workers on energy for it. Of the old teams, the four that have healers and casters
/// lost all of 24 matches to bot v5 as it was before it chose by trying mixes, and with this won
/// 21 of 40, 2026-12-23. On the cards everything can fight.)
const HELPS_FROM: u32 = 600;
/// The least the enemy's army is taken to be, or to become.
const LEAST_ARMY: u32 = 300;

#[derive(Clone)]
pub struct Builder {
    pub player: u8,
    /// Which of the two players' ticks it thinks on: its own, unless the match
    /// drew the other's (see `Bot::think_on`).
    pub turn: u8,
    pub plan: Plan,
    /// Buildings to put up, in order.
    todo: VecDeque<(usize, Site)>,
    /// How many of each building kind have been called for so far, and where.
    wanted: Vec<(usize, Site)>,
    /// Chooses the army to suit the enemy's. (None for a side with nothing that could be one.)
    composer: Option<crate::planner::Composer>,
    rng: Rng,
    /// Something being tried out is switched on (bot v5x: see `Bot::new`).
    pub alt: bool,
    /// What each kind of unit is by what's made (`tactics::trained_as`).
    trained_as: Vec<usize>,
    /// What the enemy's been seen with, by worth, the longer ago the less.
    enemy_was: BTreeMap<usize, u32>,
    /// Word from the tactical layer: the enemy's army would beat this one even at home, so more
    /// buildings that shoot are wanted.
    pub towers_wanted: bool,
    /// Whether it's hard pressed just now (see `act`).
    pressed: bool,
    /// Money kept back this round for things that come first and can't be paid for yet.
    reserve: Cost,
    /// What the economy keeps between rounds.
    economy: economy::Economy,
    /// How far every tile is on foot for this side's workers, from home and from
    /// the enemy's home, and the tick that was worked out on (see `walked`).
    walks: Option<(u64, Walks)>,
    /// Big units' ways out, and the tick and the count of buildings they
    /// were worked out at (see `ways`).
    ways: Option<((u64, usize), std::sync::Arc<Ways>)>,
    /// The buildings it makes things in, where it runs only the ones a person has handed over
    /// (`economy::handed`). A bot runs all of its own.
    only: Option<BTreeSet<u32>>,
    /// Units the tactical layer has out on something, scouting for one: they aren't stopped to
    /// be changed into something else.
    pub(crate) on_jobs: BTreeSet<u32>,
}

/// Two flow fields: every tile's distance on foot from home, and from the
/// enemy's home.
type Walks = std::sync::Arc<(Vec<u32>, Vec<u32>)>;

/// Which way the far end of the map lies from a home: a step east or west, and
/// a step south or north.
pub(crate) fn far_way(home: Pos, other: Pos) -> (i32, i32) {
    (if other.x < home.x { -1 } else { 1 }, if other.y < home.y { -1 } else { 1 })
}

/// The tile a place is in, as a side looking that way sees it. (The middle of
/// a main building four tiles wide is on the line between two tiles: it counts
/// as the one nearer the far end, so that the two players' are each other's
/// image.)
pub(crate) fn tile_facing(p: Pos, (sx, sy): (i32, i32)) -> (i32, i32) {
    ((p.x - if sx < 0 { 1 } else { 0 }).div_euclid(TILE), (p.y - if sy < 0 { 1 } else { 0 }).div_euclid(TILE))
}

/// How far every tile is on foot from a home, measured from the open tile
/// beside its main building on the side the other home lies. (It was measured
/// from the open tile nearest the building's middle, looking east first: the
/// tile east of the building at both ends of the map, which is the side
/// facing the enemy for one player and the side away from it for the other.
/// So a base spot as far from one home as the other was five tiles nearer for
/// the player in the west, who counted it as on its own side of the map where
/// the player in the east didn't: on Causeways the western bot took both far
/// corner bases and the eastern bot neither, and on Two fronts the western bot
/// alone counted the middle base as its own. Zerg against itself on Causeways
/// went to the player in the east 106 times to 15, over the map and three
/// copies of it with the starts swapped, flipped north to south and mirrored
/// west to east; measured this way, 94 times to 95. Those were with the three
/// rule changes of 2026-12-13 (where a unit comes out of its building, and how
/// units are pushed apart), tried before they went in; without them, 1 to 30
/// on the map itself became 13 to 19.)
pub(crate) fn walks_from(layer: &autorts_sim::terrain::Layer, home: Pos, other: Pos) -> Option<Vec<u32>> {
    let (sx, sy) = far_way(home, other);
    let (tx, ty) = tile_facing(home, (sx, sy));
    if layer.open(tx, ty) {
        return Some(flow_field(layer, (tx, ty)));
    }
    // The nearest open tile, ring by ring, looking toward the far end first.
    let mut seen = std::collections::BTreeSet::from([(tx, ty)]);
    let mut q = VecDeque::from([(tx, ty)]);
    while let Some((x, y)) = q.pop_front() {
        for (dx, dy) in [(sx, 0), (-sx, 0), (0, sy), (0, -sy)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= layer.w || ny >= layer.h || !seen.insert((nx, ny)) {
                continue;
            }
            if layer.open(nx, ny) {
                return Some(flow_field(layer, (nx, ny)));
            }
            q.push_back((nx, ny));
        }
    }
    None
}

/// How far a base spot is on foot by one of those measures: to its middle,
/// which is on the line between its two middle tiles (a spot is four tiles
/// wide), so half way between the two. (It was to the eastern one of the two,
/// a tile nearer the player in the east.)
pub(crate) fn spot_walk(layer: &autorts_sim::terrain::Layer, field: &[u32], (x, y): (i32, i32)) -> u32 {
    let (a, b) = (field_at(layer, field, x + 1, y + 1), field_at(layer, field, x + 2, y + 1));
    if a == FAR || b == FAR { a.min(b) } else { (a + b) / 2 }
}

fn rect_px(r: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (r.0 * TILE, r.1 * TILE, r.2 * TILE, r.3 * TILE)
}

/// What this side's big units need of where its buildings go. Buildings
/// stand a tile apart, which lets small units between them and nothing
/// bigger: to a unit two tiles across, a row of them is a wall. So a spot is
/// refused if a building there would leave any place that makes big units
/// turning them out where they can't walk to the enemy from.
pub(crate) struct Ways {
    /// For each kind of ground this side's big walking units go by (a layer
    /// of the map): the layer, the tile of the open map nearest the enemy's
    /// first building, and the middles of this side's buildings that make
    /// such units and, as things stand, turn them out where they can walk
    /// there from.
    layers: Vec<(usize, (i32, i32), Vec<Pos>)>,
    /// This side's way round of reading the map, for the last of a tie.
    frame: crate::frame::Frame,
    /// Where buildings are about to go up, a worker on its way to each. (Two
    /// sites chosen within a few seconds were each fine alone and shut the way out together:
    /// up to a sixth of an army stood boxed in where it was made, for minutes. 2026-12-22.)
    coming: Vec<Coming>,
    /// For each of the layers, as things are with those up: every tile that can be walked to
    /// from the goal (`flood`), and each building that makes big units with its way out
    /// (`exit`). Worked out the first time they're wanted.
    within: Vec<std::sync::OnceLock<Within>>,
}

type Within = (Vec<bool>, Vec<(Pos, Option<(i32, i32)>)>);

/// A stretch of tiles: its left and top, and its width and height.
type Tiles = (i32, i32, i32, i32);

/// A building that's about to go up: its kind, and where.
type Coming = (usize, Tiles);

/// Stretches of tiles buildings would close to units of a layer: left, top, right, bottom.
type Shut<'a> = &'a [(i32, i32, i32, i32)];

impl Ways {
    pub(crate) fn new(g: &Game, intel: &Intel, p: u8) -> Ways {
        let faction = g.player(p).faction;
        let mut ids: Vec<usize> = (0..g.units.len()).filter(|&u| g.units[u].faction == faction && g.world.kinds[u].mask != 0 && !g.world.kinds[u].flies() && g.world.kinds[u].wide()).map(|u| g.world.kinds[u].layer).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut layers = Vec::new();
        for li in ids {
            let layer = &g.world.layers[li];
            let (ex, ey) = intel.frame.tile(intel.enemy_home);
            // The open map: the biggest stretch of the layer that hangs
            // together, and the tile of it nearest the enemy. (Not just any
            // tile by the enemy's first building: the enemy builds round
            // that, and a corner it's closed off is no way out.)
            let mut seen = vec![false; (layer.w * layer.h) as usize];
            let mut biggest: Option<(usize, Vec<bool>)> = None;
            for y in 0..layer.h {
                for x in 0..layer.w {
                    if seen[(y * layer.w + x) as usize] || !layer.open(x, y) {
                        continue;
                    }
                    let part = Ways::flood(layer, (x, y), &[]);
                    let size = part.iter().filter(|&&r| r).count();
                    for (s, &r) in seen.iter_mut().zip(&part) {
                        *s |= r;
                    }
                    // (Of two stretches as big, the one this side reads
                    // first: not the first come to from the north-west.)
                    let first = |part: &[bool]| (0..layer.w * layer.h).filter(|&i| part[i as usize]).map(|i| intel.frame.key(Pos::tile_center(i % layer.w, i / layer.w))).min();
                    if biggest.as_ref().is_none_or(|b| size > b.0 || (size == b.0 && first(&part) < first(&b.1))) {
                        biggest = Some((size, part));
                    }
                }
            }
            let Some((_, reached)) = biggest else { continue };
            let Some(goal) = (0..layer.w * layer.h).filter(|&i| reached[i as usize]).map(|i| (i % layer.w, i / layer.w)).min_by_key(|&(x, y)| (((x - ex) as i64).pow(2) + ((y - ey) as i64).pow(2), intel.frame.key(Pos::tile_center(x, y)))) else { continue };
            let makers: Vec<Pos> = g
                .buildings
                .iter()
                .filter(|b| b.owner == p && g.building_kinds[b.kind].trains.iter().any(|&u| g.world.kinds[u].layer == li))
                .map(|b| g.building_center(b))
                .filter(|&c| Ways::exit(layer, &intel.frame, c, &[]).is_some_and(|t| reached[(t.1 * layer.w + t.0) as usize]))
                .collect();
            layers.push((li, goal, makers));
        }
        let within = layers.iter().map(|_| std::sync::OnceLock::new()).collect();
        Ways { layers, frame: intel.frame, coming: Vec::new(), within }
    }

    /// The same, with these buildings about to go up.
    pub(crate) fn with_coming(mut self, coming: Vec<Coming>) -> Ways {
        self.coming = coming;
        self
    }

    /// Whether a building of this kind here would leave them all their way
    /// out (and have one itself, if it makes big units).
    pub(crate) fn keeps_open(&self, g: &Game, kind: usize, x: i32, y: i32) -> bool {
        let k = &g.building_kinds[kind];
        let middle = |(x, y, w, h): Tiles| Pos::new(x * TILE + w * TILE / 2, y * TILE + h * TILE / 2);
        for ((li, goal, makers), within) in self.layers.iter().zip(&self.within) {
            let layer = &g.world.layers[*li];
            let makes = |k: usize| g.building_kinds[k].trains.iter().any(|&u| g.world.kinds[u].layer == *li);
            // (Those that are about to go up need their way out as much as those that stand: of
            // two dens chosen in the same second the second shut in the first, and up to an
            // eighth of an army stood in a corner of the base for minutes: 2026-12-23.)
            let soon: Vec<Pos> = self.coming.iter().filter(|c| makes(c.0)).map(|c| middle(c.1)).collect();
            if makers.is_empty() && soon.is_empty() && !makes(kind) {
                continue;
            }
            // (A unit of the layer needs every tile within its clearance open.)
            let c = layer.clear;
            let shut: Vec<_> = std::iter::once(&(x, y, k.w, k.h)).chain(self.coming.iter().map(|c| &c.1)).map(|&(x, y, w, h)| (x - c, y - c, x + w + c, y + h + c)).collect();
            let shut = &shut[..];
            let own = makes(kind).then(|| middle((x, y, k.w, k.h)));
            let (within, ways_out) = within.get_or_init(|| {
                let reached = Ways::flood(layer, *goal, &shut[1..]);
                let out = |m: Pos| (m, Ways::exit(layer, &self.frame, m, &shut[1..]));
                // (One that's shut in already is no reason to refuse every place there is.)
                let gets_out = |o: &(Pos, Option<(i32, i32)>)| o.1.is_some_and(|(x, y)| reached[(y * layer.w + x) as usize]);
                let outs = makers.iter().map(|&m| out(m)).chain(soon.iter().map(|&m| out(m)).filter(gets_out)).collect();
                (reached, outs)
            });
            let mut outs = Vec::with_capacity(ways_out.len() + 1);
            for &(m, out) in ways_out {
                // (The way out it had is still the nearest, unless this would stand on it.)
                let out = if out.is_some_and(|(x, y)| Ways::closed(layer, x, y, &shut[..1])) { Ways::exit(layer, &self.frame, m, shut) } else { out };
                let Some(out) = out else { return false };
                outs.push(out);
            }
            if let Some(own) = own {
                let Some(out) = Ways::exit(layer, &self.frame, own, shut) else { return false };
                outs.push(out);
            }
            // (Mostly there's a way round it, and then it's enough that each of them had its
            // way out without it. In a big base every place tried was asked about by walking
            // from forty buildings: one look for a place took 95 thousandths of a second,
            // 2026-12-22.)
            if !Ways::closed(layer, goal.0, goal.1, shut) && Ways::goes_round(layer, shut[0], &shut[1..]) {
                if outs.iter().all(|&(x, y)| within[(y * layer.w + x) as usize]) {
                    continue;
                }
                return false;
            }
            if !Ways::joined(layer, *goal, &outs, shut) {
                return false;
            }
        }
        true
    }

    /// Whether the open tiles right round a stretch hang together, each next to the one
    /// before: then shutting the stretch parts nobody from anybody, since whoever walked
    /// through it can walk round it.
    pub(crate) fn goes_round(layer: &autorts_sim::terrain::Layer, (x0, y0, x1, y1): Tiles, others: Shut) -> bool {
        let top = (x0 - 1..x1).map(|x| (x, y0 - 1));
        let right = (y0 - 1..y1).map(|y| (x1, y));
        let bottom = (x0..=x1).rev().map(|x| (x, y1));
        let left = (y0..=y1).rev().map(|y| (x0 - 1, y));
        let round: Vec<(i32, i32)> = top.chain(right).chain(bottom).chain(left).collect();
        let open = |(x, y): (i32, i32)| !Ways::closed(layer, x, y, others);
        // How many times the open tiles leave off, going round once.
        let ends = (0..round.len()).filter(|&i| {
            let (a, b) = (round[i], round[(i + 1) % round.len()]);
            open(a) && !(open(b) && layer.crossable(a.0, a.1, b.0, b.1))
        });
        ends.count() <= 1
    }

    pub(crate) fn closed(layer: &autorts_sim::terrain::Layer, x: i32, y: i32, shut: Shut) -> bool {
        !layer.open(x, y) || shut.iter().any(|&(x0, y0, x1, y1)| x >= x0 && x < x1 && y >= y0 && y < y1)
    }

    /// Whether every one of some tiles of a layer can be walked to from
    /// `goal`: what `flood` from the goal says of each of them, for less
    /// work.
    ///
    /// `flood` goes over the whole map, and this is asked of every tile a
    /// building is tried on: a third of those are refused, and a turn that
    /// tried eighty had spent ten thousandths of a second on it. So each tile
    /// is walked from toward the goal, the nearest tile to the goal first,
    /// until it meets the goal or a tile already known to join it: a strip
    /// of the map where the flood covers all of it. A tile that's shut in
    /// runs out of tiles to try, which is soon when the place it's shut in
    /// is small. (A step can be walked both ways or neither,
    /// `Layer::crossable`, so walking toward the goal finds what walking
    /// from it would.)
    pub(crate) fn joined(layer: &autorts_sim::terrain::Layer, goal: (i32, i32), from: &[(i32, i32)], shut: Shut) -> bool {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        if from.is_empty() {
            return true;
        }
        if Ways::closed(layer, goal.0, goal.1, shut) {
            return false;
        }
        let at = |(x, y): (i32, i32)| (y * layer.w + x) as usize;
        // 0: not looked at. 1: joins the goal. Otherwise: looked at in the
        // walk with that number.
        let mut mark = vec![0u32; (layer.w * layer.h) as usize];
        mark[at(goal)] = 1;
        let mut tried: Vec<usize> = Vec::new();
        for (n, &start) in from.iter().enumerate() {
            if start.0 < 0 || start.1 < 0 || start.0 >= layer.w || start.1 >= layer.h || Ways::closed(layer, start.0, start.1, shut) {
                return false;
            }
            if mark[at(start)] == 1 {
                continue;
            }
            let walk = n as u32 + 2;
            let to_goal = |(x, y): (i32, i32)| ((x - goal.0) as i64).pow(2) + ((y - goal.1) as i64).pow(2);
            let mut open = BinaryHeap::from([Reverse((to_goal(start), start.1, start.0))]);
            tried.clear();
            tried.push(at(start));
            mark[at(start)] = walk;
            let mut met = false;
            'walk: while let Some(Reverse((_, y, x))) = open.pop() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= layer.w || ny >= layer.h || mark[at((nx, ny))] == walk || Ways::closed(layer, nx, ny, shut) || !layer.crossable(x, y, nx, ny) {
                        continue;
                    }
                    if mark[at((nx, ny))] == 1 {
                        met = true;
                        break 'walk;
                    }
                    mark[at((nx, ny))] = walk;
                    tried.push(at((nx, ny)));
                    open.push(Reverse((to_goal((nx, ny)), ny, nx)));
                }
            }
            if !met {
                return false;
            }
            // Everything this walk went over joins the goal too.
            for &i in &tried {
                mark[i] = 1;
            }
        }
        true
    }

    /// Every tile of a layer that can be walked to from one of them.
    pub(crate) fn flood(layer: &autorts_sim::terrain::Layer, from: (i32, i32), shut: Shut) -> Vec<bool> {
        let mut reached = vec![false; (layer.w * layer.h) as usize];
        if Ways::closed(layer, from.0, from.1, shut) {
            return reached;
        }
        let mut q = VecDeque::new();
        reached[(from.1 * layer.w + from.0) as usize] = true;
        q.push_back(from);
        while let Some((x, y)) = q.pop_front() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= layer.w || ny >= layer.h || reached[(ny * layer.w + nx) as usize] || Ways::closed(layer, nx, ny, shut) || !layer.crossable(x, y, nx, ny) {
                    continue;
                }
                reached[(ny * layer.w + nx) as usize] = true;
                q.push_back((nx, ny));
            }
        }
        reached
    }

    /// Where a unit of a layer made in a building appears: the open tile
    /// whose middle is nearest the building's middle, and of several as
    /// near, the one nearest the middle of the map (as `World::spawn` puts
    /// it, with `Layer::open_near`).
    ///
    /// It went out from the building's middle tile east first, then west,
    /// south and north, as the game once did: so a building was let stand
    /// where it shut the east side of a place that makes big units from one
    /// end of a map, and its twin wasn't from the other. (Four teams with big
    /// units put a building up two tiles off its twin's place on Causeways,
    /// four minutes and more in: maps/README.md, "Found while drawing them",
    /// 3r.)
    pub(crate) fn exit(layer: &autorts_sim::terrain::Layer, frame: &crate::frame::Frame, from: Pos, shut: Shut) -> Option<(i32, i32)> {
        let middle = Pos::new(layer.w * TILE / 2, layer.h * TILE / 2);
        let (tx, ty) = from.tile();
        // A wider box each time: a tile outside it is more than `r` tiles
        // from the place, so the nearest inside it within `r` is the nearest
        // of all.
        let mut r = 2;
        loop {
            let reach = (r as i64 * TILE as i64).pow(2);
            let best = (ty - r..=ty + r)
                .flat_map(|y| (tx - r..=tx + r).map(move |x| (x, y)))
                .filter(|&(x, y)| !Ways::closed(layer, x, y, shut))
                .map(|(x, y)| (Pos::tile_center(x, y), x, y))
                .filter(|(p, _, _)| p.dist2(from) <= reach)
                .min_by_key(|&(p, _, _)| (p.dist2(from), p.dist2(middle), frame.key(p)));
            if let Some((_, x, y)) = best {
                return Some((x, y));
            }
            if r > layer.w.max(layer.h) {
                return None;
            }
            r *= 2;
        }
    }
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
        // The buildings a side starts with count as called for, so they're replaced.
        let mut wanted = vec![(0usize, Site::Main); g.building_kinds.len()];
        for b in g.buildings.iter().filter(|b| b.owner == player) {
            wanted[b.kind] = (wanted[b.kind].0 + 1, Site::Expansion);
        }
        let composer = (!plan.army.is_empty()).then(|| crate::planner::Composer::new(g, player));
        Builder { player, turn: player, plan, todo: VecDeque::new(), wanted, composer, rng: Rng::new(seed), alt: false, trained_as: (0..g.units.len()).map(|k| crate::tactics::trained_as(g, k)).collect(), enemy_was: BTreeMap::new(), towers_wanted: false, pressed: false, reserve: Cost::default(), economy: economy::Economy::default(), walks: None, ways: None, only: None, on_jobs: BTreeSet::new() }
    }

    /// What it's going by this tick, without the places, for `trace`.
    pub fn says(&self, g: &Game) -> String {
        if !(g.world.tick + self.turn as u64 * 5).is_multiple_of(12) {
            return String::new();
        }
        format!(
            "army {:?}, to build {:?}, called for {:?}, pressed {}, towers {}, kept back {:?}, economy {:?}, composer {:?}",
            self.plan.army,
            self.todo,
            self.wanted.iter().enumerate().filter(|w| w.1.0 > 0).collect::<Vec<_>>(),
            self.pressed,
            self.towers_wanted,
            self.reserve,
            self.economy,
            self.composer.as_ref().map(|c| (&c.ranked, c.pending, c.enemy_worth, c.by_supply, c.air_threat))
        )
    }

    /// What it's about, in a line, for logs: what's on its list and what it's
    /// keeping money back for.
    pub fn describe_state(&self, g: &Game) -> String {
        let list: Vec<&str> = self.todo.iter().map(|t| g.building_kinds[t.0].id.as_str()).collect();
        let army: Vec<String> = self.plan.army.iter().map(|(k, s)| format!("{} {s}", g.world.kinds[*k].id)).collect();
        let really: u32 = g.world.units.iter().filter(|u| u.owner != self.player && g.units[u.kind].gather.is_empty() && !g.combat_kinds[u.kind].attacks.is_empty()).map(|u| crate::planner::worth(g, u.kind)).sum();
        format!(
            "list [{}] aside {}/{} army [{}]{} enemy {} (really {really}){}{} could add {}",
            list.join(", "),
            self.reserve.matter,
            self.reserve.energy,
            army.join(", "),
            if self.pressed { " emergency" } else { "" },
            self.economy.reckoned,
            if self.economy.exposed { " exposed" } else { "" },
            if self.economy.incoming { " incoming" } else { "" },
            self.potential(g, 20 * TICKS_PER_SECOND).len()
        )
    }

    /// This player's finished main buildings: the ones that train its worker.
    pub fn halls(&self, g: &Game) -> Vec<u32> {
        let wk = self.plan.worker;
        g.buildings
            .iter()
            .filter(|b| b.owner == self.player && b.complete && g.building_kinds[b.kind].trains.contains(&wk))
            .map(|b| b.id)
            .collect()
    }

    /// Whether something can be paid for beside what's promised and what's kept back.
    fn afford(&self, g: &Game, c: Cost) -> bool {
        let r = g.promised(self.player);
        // (Energy that's being saved for is no matter to what costs none.)
        let energy = if c.energy == 0 { 0 } else { c.energy + r.energy + self.reserve.energy };
        g.player(self.player).can_afford(Cost { matter: c.matter + r.matter + self.reserve.matter, energy })
    }

    fn live_energy(&self, g: &Game, b: &autorts_sim::game::Building) -> bool {
        g.building_kinds[b.kind].on_node == Some(Resource::Energy) && b.node.is_some_and(|n| g.nodes[n].remaining_milli > 0)
    }

    /// How many of a building kind this player has, started or finished. Energy
    /// buildings on dry nodes don't count. A building upgraded from it counts as
    /// one.
    fn have(&self, g: &Game, kind: usize) -> usize {
        let energy = g.building_kinds[kind].on_node == Some(Resource::Energy);
        g.buildings.iter().filter(|b| b.owner == self.player && g.building_kinds[b.kind].counts_as.contains(&kind) && (!energy || self.live_energy(g, b))).count()
    }

    /// How many of a building kind are on their way: workers sent to put one
    /// up, and buildings upgrading into one.
    fn pending(&self, g: &Game, kind: usize) -> usize {
        let sent = g.tasks.iter().filter(|(id, t)| matches!(t, Task::Build { kind: k, .. } if *k == kind) && g.world.unit(**id).is_some_and(|u| u.owner == self.player)).count();
        let upgrading = g
            .buildings
            .iter()
            .filter(|b| b.owner == self.player && b.queue.iter().chain(b.active.iter().map(|a| &a.job)).any(|j| *j == Job::Upgrade { into: kind }))
            .count();
        sent + upgrading
    }

    /// For a building that only comes by upgrading another: the building of this
    /// player's to upgrade (the least busy finished one it's upgraded from), and
    /// whether it can start now.
    fn upgrade_site(&self, g: &Game, kind: usize) -> Option<(u32, Result<Cost, Refusal>)> {
        let from = g.building_kinds[kind].upgraded_from?;
        g.buildings
            .iter()
            .filter(|b| b.owner == self.player && b.kind == from && b.complete)
            .min_by_key(|b| (b.queue.len() + b.active.len(), b.id))
            .map(|b| (b.id, g.check_upgrade(b.id, kind)))
    }

    fn want(&mut self, kind: usize, site: Site) {
        self.wanted[kind] = (self.wanted[kind].0 + 1, site);
        self.todo.push_back((kind, site));
    }

    /// How many of a unit kind are queued or being made.
    fn making(&self, g: &Game, kind: usize) -> usize {
        g.buildings
            .iter()
            .filter(|b| b.owner == self.player)
            .flat_map(|b| b.queue.iter().chain(b.active.iter().map(|a| &a.job)))
            .filter(|j| matches!(j, Job::Train { kind: k, .. } if *k == kind))
            .count()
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

    fn workers(&self, g: &Game) -> usize {
        g.count_units(self.player, self.plan.worker)
    }

    /// How far every tile is on foot for this side's workers, from home and from
    /// the enemy's home: a place across a cliff or a river is near as the crow
    /// flies and may be a long way round. Worked out again every ten seconds,
    /// since buildings going up and coming down change the ways through.
    fn walked(&mut self, g: &Game, intel: &Intel) -> Option<Walks> {
        if let Some((at, walks)) = &self.walks
            && g.world.tick < at + 10 * TICKS_PER_SECOND as u64
        {
            return Some(walks.clone());
        }
        let layer = &g.world.layers[g.world.kinds[self.plan.worker].layer];
        let walks: Walks = std::sync::Arc::new((walks_from(layer, intel.home, intel.enemy_home)?, walks_from(layer, intel.enemy_home, intel.home)?));
        self.walks = Some((g.world.tick, walks.clone()));
        Some(walks)
    }

    /// Big units' ways out as things stand (`Ways`), worked out once for
    /// every place a turn asks about: again when the tick or the count of
    /// buildings has changed. (A turn late in a match looks for a place for
    /// ten buildings, and worked the same thing out for each: half a
    /// thousandth of a second a time, five in a turn.)
    fn ways(&mut self, g: &Game, intel: &Intel) -> std::sync::Arc<Ways> {
        let coming = self.coming(g);
        let now = (g.world.tick, g.buildings.len() + coming.len());
        if let Some((at, ways)) = &self.ways
            && *at == now
        {
            return ways.clone();
        }
        let ways = std::sync::Arc::new(Ways::new(g, intel, self.player).with_coming(coming));
        self.ways = Some((now, ways.clone()));
        ways
    }

    /// Where this side's buildings are about to go up, a worker on its way to each.
    fn coming(&self, g: &Game) -> Vec<Coming> {
        g.tasks
            .iter()
            .filter(|(id, _)| g.world.unit(**id).is_some_and(|u| u.owner == self.player))
            .filter_map(|(_, t)| if let Task::Build { kind, x, y, .. } = t { Some((*kind, (*x, *y, g.building_kinds[*kind].w, g.building_kinds[*kind].h))) } else { None })
            .collect()
    }

    /// Whether a building here would leave a tile's room to every one that's coming, as
    /// `clear_around` leaves it to those that stand.
    fn clear_of(coming: &[Coming], x: i32, y: i32, w: i32, h: i32) -> bool {
        !coming.iter().any(|&(_, (bx, by, bw, bh))| x <= bx + bw && bx <= x + w && y <= by + bh && by <= y + h)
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
                // (By its middle: its north-west tile is its near corner from one end of the map and
                // its far one from the other.)
                let known_at = |kn: &crate::intel::Known| {
                    let k = &g.building_kinds[kn.kind];
                    Pos::new(kn.x * TILE + k.w * TILE / 2, kn.y * TILE + k.h * TILE / 2)
                };
                let enemy_near = |c: Pos| {
                    intel.known.values().any(|kn| known_at(kn).dist(c) < 12 * TILE as i64) || intel.seen.iter().any(|s| s.pos.dist(c) < 8 * TILE as i64)
                };
                // (Nearest and this side of the map are measured on foot, as its
                // workers will walk it, and a spot they can't walk to is left
                // out: a base right behind a cliff is near as the crow flies and
                // may be the farthest of all to get to.)
                let walks = self.walked(g, intel);
                let layer = &g.world.layers[g.world.kinds[self.plan.worker].layer];
                let on_foot = |field: &[u32], x: i32, y: i32| spot_walk(layer, field, (x, y));
                let mut spots: Vec<(i32, i32)> = g.base_spots().into_iter().chain(g.start_tile(p)).collect();
                // (A spot's very middle, which is on the line between two
                // tiles. The middle of the tile east of that is half a tile
                // nearer one side's home than its twin is to the other's.)
                let middle = |x: i32, y: i32| Pos::new(x * TILE + 2 * TILE, y * TILE + 3 * TILE / 2);
                spots.retain(|&(x, y)| {
                    let c = middle(x, y);
                    let this_side = match &walks {
                        Some(w) => on_foot(&w.0, x, y) != FAR && on_foot(&w.0, x, y) <= on_foot(&w.1, x, y),
                        None => c.dist(intel.home) <= c.dist(intel.enemy_home),
                    };
                    !taken(x, y) && g.can_place(p, kind, x, y) && !enemy_near(c) && this_side
                });
                // (Of two spots as near, the first as this side reads the map, `Frame`.)
                spots.sort_by_key(|&(x, y)| (walks.as_ref().map_or(0, |w| on_foot(&w.0, x, y)), middle(x, y).dist(intel.home), intel.frame.key(middle(x, y))));
                spots.first().copied()
            }
            Site::Energy => g
                .nodes
                .iter()
                .filter(|n| n.resource == Resource::Energy && n.remaining_milli > 0 && g.can_place(p, kind, n.rect.0, n.rect.1))
                .map(|n| (halls.iter().map(|hp| dist_to_rect(*hp, rect_px(n.rect))).min().unwrap_or(i64::MAX), n))
                .filter(|(d, _)| *d < 24 * TILE as i64)
                // (Of two as near, the first as this side reads the map.)
                .min_by_key(|(d, n)| {
                    let middle = Pos::new(n.rect.0 * TILE + n.rect.2 * TILE / 2, n.rect.1 * TILE + n.rect.3 * TILE / 2);
                    (*d, intel.frame.key(middle))
                })
                .map(|(_, n)| (n.rect.0, n.rect.1)),
            // Rings round the very middle of a main building
            // (or the point in front of the base), gone through as this side
            // reads the map, so that the two sides' buildings go up as each
            // other's image (`frame::ring`).
            Site::Main | Site::Defense => {
                let mut centres: Vec<Pos> = Vec::new();
                if site == Site::Defense
                    && let Some(front) = halls.iter().min_by_key(|c| c.dist(intel.enemy_home))
                {
                    let d = front.dist(intel.enemy_home).max(1);
                    let step = 5 * TILE as i64;
                    centres.push(Pos::new(front.x + ((intel.enemy_home.x - front.x) as i64 * step / d) as i32, front.y + ((intel.enemy_home.y - front.y) as i64 * step / d) as i32));
                }
                centres.extend(halls.iter().copied());
                if centres.is_empty() {
                    centres.push(intel.home);
                }
                let first = if site == Site::Defense { 0 } else { 3 };
                let mut ways: Option<std::sync::Arc<Ways>> = None;
                let coming = self.coming(g);
                for c in centres {
                    let level_at = intel.frame.tile(c);
                    for r in first..18i32 {
                        // Each ring from a different corner, so buildings
                        // don't all line up on one side.
                        let turn = self.rng.below(4) as i32;
                        for (x, y) in crate::frame::ring(&intel.frame, c, w, h, r, turn) {
                            if g.can_place(p, kind, x, y) && Builder::clear_of(&coming, x, y, w, h) && clear_around(g, x, y, w, h) && same_level(g, level_at, (x, y)) && ways.get_or_insert_with(|| self.ways(g, intel)).keeps_open(g, kind, x, y) {
                                return Some((x, y));
                            }
                        }
                    }
                }
                None
            }
        }
    }

    /// Buildings that were called for and are gone (destroyed, or their builder was killed on
    /// the way) go back on the list, a main building first.
    fn replace_lost(&mut self, g: &Game) {
        for kind in 0..self.wanted.len() {
            let (n, site) = self.wanted[kind];
            if n == 0 {
                continue;
            }
            let listed = self.todo.iter().filter(|t| t.0 == kind).count();
            let missing = n.saturating_sub(self.have(g, kind) + self.pending(g, kind) + listed);
            for _ in 0..missing {
                if g.building_kinds[kind].trains.contains(&self.plan.worker) {
                    self.todo.push_front((kind, Site::Expansion));
                } else {
                    self.todo.push_back((kind, site));
                }
            }
        }
    }

    /// Puts a building that's waiting on the list at the front of it.
    fn bring_forward(&mut self, kind: usize) {
        if let Some(i) = self.todo.iter().position(|t| t.0 == kind) {
            let t = self.todo.remove(i).unwrap();
            self.todo.push_front(t);
        }
    }

    /// Whether it's for this layer to say what a building makes.
    fn runs(&self, building: u32) -> bool {
        self.only.as_ref().is_none_or(|o| o.contains(&building))
    }

    /// Whether a unit could be made now, money aside: some finished building of
    /// this player's trains it, and what it requires is built.
    fn makeable(&self, g: &Game, unit: usize) -> bool {
        let p = self.player;
        let done = |kind: usize| g.buildings.iter().any(|b| b.owner == p && g.building_kinds[b.kind].counts_as.contains(&kind) && b.complete);
        if self.only.is_some() {
            return g.units[unit].requires.iter().all(|&r| done(r)) && g.buildings.iter().any(|b| b.owner == p && b.complete && self.runs(b.id) && g.building_kinds[b.kind].trains.contains(&unit));
        }
        g.units[unit].requires.iter().all(|&r| done(r)) && (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&unit) && done(b))
    }

    /// Whether this faction's army comes from its main buildings alone (Zerg).
    fn only_halls_train(&self, g: &Game) -> bool {
        let halls = self.halls(g);
        !g.buildings.iter().any(|b| b.owner == self.player && b.complete && !g.building_kinds[b.kind].trains.is_empty() && !halls.contains(&b.id))
    }

    /// What there is to make an army with, and what's known of the enemy's, for choosing by
    /// trying mixes.
    fn take_stock(&mut self, g: &Game, intel: &Intel) {
        let p = self.player;
        let known: u32 = intel.roster().map(|r| crate::planner::worth(g, r.kind)).sum();
        // What it's been seen with before fades, by half in some two and a half minutes.
        let round = g.world.tick / 12;
        if round.is_multiple_of(20) {
            let mut now: BTreeMap<usize, u32> = BTreeMap::new();
            for r in intel.roster() {
                *now.entry(self.trained_as[r.kind]).or_default() += crate::planner::worth(g, r.kind);
            }
            for (k, was) in std::mem::take(&mut self.enemy_was) {
                let n = now.entry(k).or_default();
                *n = (*n).max(was * 19 / 20);
            }
            self.enemy_was = now;
        }
        // (Energy comes in besides, a fifth as much or so.)
        let income = self.income_per_second() as f64 * 1.2 / TICKS_PER_SECOND as f64;
        let mut places = vec![0; g.building_kinds.len()];
        let mut up = places.clone();
        for b in g.buildings.iter().filter(|b| b.owner == p && self.runs(b.id)) {
            // (One upgraded from another is a place for whatever that made.)
            let k = &g.building_kinds[b.kind];
            for &of in &k.counts_as {
                places[of] += k.slots;
                up[of] += if b.complete { k.slots } else { 0 };
            }
        }
        let Some(composer) = self.composer.as_mut() else { return };
        let mut army: Vec<(usize, u32)> = Vec::new();
        for u in (0..g.units.len()).filter(|&u| g.units[u].faction == g.player(p).faction && g.units[u].gather.is_empty()) {
            let n = g.count_units(p, u) as u32;
            if n > 0 {
                let (k, w) = (self.trained_as[u], n * crate::planner::worth(g, u));
                match army.iter_mut().find(|a| a.0 == k) {
                    Some(a) => a.1 += w,
                    None => army.push((k, w)),
                }
            }
        }
        let mine: u32 = army.iter().map(|a| a.1).sum();
        let (matter, energy) = g.spendable(p);
        let bank = matter.min(BANK_COUNTS) + energy.min(matter).min(BANK_COUNTS);
        // The enemy's army is reckoned as the tactical layer reckons it: half way from what's
        // known of it to as much as this side has, if that's more.
        let reckoned = known.max((known + mine) / 2).max(LEAST_ARMY);
        composer.enemy_worth = reckoned;
        let young = composer.search.known() < YOUNG;
        composer.means = crate::planner::Means {
            army,
            small: mine < HELPS_FROM,
            later: (bank as f64 + income * crate::planner::PAYS_IN_TICKS).max(LEAST_SPENT) as u32,
            places,
            up,
            soon: income + bank as f64 / (SOON_SECONDS * TICKS_PER_SECOND) as f64,
            seen: known as f64 / reckoned as f64,
            past: self.enemy_was.iter().map(|(&k, &w)| (k, w)).collect(),
            // (A trial takes some 10, 20 or 35 thousandths of a second, by its size.)
            trials: if young { [3, 2, 1][crate::planner::mixes::size_of(reckoned as f64)] } else { 1 },
        };
    }

    /// The kinds of building there are, finished or not, on the list, or on their way.
    fn up_or_to_come(&self, g: &Game) -> BTreeSet<usize> {
        let p = self.player;
        let mut built: BTreeSet<usize> = g.buildings.iter().filter(|b| b.owner == p).map(|b| b.kind).collect();
        built.extend(self.todo.iter().map(|t| t.0));
        built.extend(g.tasks.iter().filter(|(id, _)| g.world.unit(**id).is_some_and(|u| u.owner == p)).filter_map(|(_, t)| if let Task::Build { kind, .. } = t { Some(*kind) } else { None }));
        // (A Hive's still a Lair to what needs one, and one that's on its way is as good as up:
        // or another Hatchery's made into one, and another, each time the army's looked at.)
        built.extend(g.buildings.iter().filter(|b| b.owner == p).flat_map(|b| b.queue.iter().chain(b.active.iter().map(|a| &a.job))).filter_map(|j| if let Job::Upgrade { into } = j { Some(*into) } else { None }));
        built.iter().flat_map(|&k| g.building_kinds[k].counts_as.iter().copied()).collect()
    }

    /// Chooses the army again, to suit the enemy's, and puts the buildings it needs at the front
    /// of the list when there's no time to lose with them.
    fn recompose(&mut self, g: &Game, intel: &Intel) {
        let p = self.player;
        let round = g.world.tick / 12;
        let Some(tried) = self.composer.as_ref().map(|c| c.search.known()) else { return };
        // (Every other round once it knows a good deal.)
        if tried >= YOUNG && !round.is_multiple_of(2) {
            return;
        }
        self.take_stock(g, intel);
        let built = self.up_or_to_come(g);
        let short = self.supply_short(g);
        let among = self.only.is_some().then(|| self.within_reach(g));
        let Some(composer) = self.composer.as_mut() else { return };
        let finished: BTreeSet<usize> = g.buildings.iter().filter(|b| b.owner == p && b.complete).flat_map(|b| g.building_kinds[b.kind].counts_as.iter().copied()).collect();
        // (Anything of the enemy's that flies and fights, whether or not it's been seen able to
        // make it yet; and anything seen flying.)
        let faction = g.player(intel.enemy).faction;
        composer.air_threat = (0..g.units.len()).any(|u| g.units[u].faction == faction && g.world.kinds[u].flies() && crate::intel::fights(g, u)) || intel.roster().any(|r| g.world.kinds[r.kind].flies());
        // The enemy's army, by every fighter of its that's remembered and what they cost.
        let mut by_kind: BTreeMap<usize, i64> = BTreeMap::new();
        for r in intel.roster() {
            *by_kind.entry(self.trained_as[r.kind]).or_default() += crate::planner::worth(g, r.kind) as i64;
        }
        let mut mix: Vec<(usize, i64)> = by_kind.into_iter().collect();
        mix.sort_by_key(|&(k, w)| (std::cmp::Reverse(w), k));
        composer.by_supply = short;
        if self.only.is_some() {
            // (A person's buildings, handed over: see `economy::handed`.)
            composer.among = among;
            let chosen = composer.compose(g, &mix, &built, &finished);
            self.take_up(g, chosen.map(|c| c.army));
            return;
        }
        let Some(crate::planner::Composition { army, tech }) = composer.compose(g, &mix, &built, &finished) else { return };
        // How many times better the best army there could be is than the best with what's up or
        // going up: when it's more than twice, the buildings for it can't wait. (Unless the
        // enemy's army is on its way, and then what can be made already has to do.)
        let urgent = composer.search.times_better().is_none_or(|t| t > 2.0 && !self.pressed);
        (self.plan.army, self.plan.changes) = crate::planner::split_changes(g, army);
        // (Before anything's been seen of the enemy's army there's no hurry: the first of them go
        // up when they'd be needed, see `projects`.)
        if mix.is_empty() || !round.is_multiple_of(20) {
            return;
        }
        // What it needs comes before the rest of the list, requirements first. Not while the
        // enemy's army is the stronger, though, unless they can't wait: then it's no time to be
        // spending on buildings.
        let mine: i64 = g.world.units.iter().filter(|u| u.owner == p && g.units[u.kind].gather.is_empty()).map(|u| intel.unit_power(g, u.id)).sum();
        if self.economy.at_home || (intel.enemy_power > mine && !urgent) {
            return;
        }
        // And spending on new buildings is kept in proportion to the army: at most
        // half of what the army's worth, for each unit's buildings.
        let cost = |bs: &[usize]| -> u32 { bs.iter().map(|&b| g.building_kinds[b].cost.matter + g.building_kinds[b].cost.energy).sum() };
        let army_worth: u32 = g.world.units.iter().filter(|u| u.owner == p && g.units[u.kind].gather.is_empty()).map(|u| crate::planner::worth(g, u.kind)).sum();
        let mut add: Vec<usize> = Vec::new();
        for group in &tech {
            if cost(group) * 2 > army_worth {
                // (One unit's buildings, when it can't wait.)
                if urgent && add.is_empty() {
                    add.extend(group.iter().copied());
                }
                break;
            }
            add.extend(group.iter().copied());
        }
        // (Nor are they bought with the enemy's army the stronger and this side's worth less than
        // they cost: see `projects`.)
        if self.economy.exposed && army_worth < cost(&add) {
            return;
        }
        for &b in add.iter().rev() {
            self.wanted[b] = (self.wanted[b].0 + 1, Site::Main);
            self.todo.push_front((b, Site::Main));
        }
    }

    /// Research: whatever improves the army most for its cost, in a building
    /// that isn't busy. One that can't be paid for yet has its cost set aside,
    /// so that what comes after spends only what's over: if the units there
    /// are that it improves cost `SAVE_AT` times as much.
    fn research(&mut self, g: &mut Game) {
        let p = self.player;
        let mut can: Vec<(f64, u32, String, Cost)> = Vec::new();
        let army = self.to_improve(g);
        for b in g.buildings.iter().filter(|b| b.owner == p && b.complete && b.active.is_empty() && b.queue.is_empty() && self.runs(b.id)) {
            let k = &g.building_kinds[b.kind];
            // A building that also trains units only researches if there's another
            // like it to carry on training.
            if !k.trains.is_empty() && g.buildings.iter().filter(|o| o.owner == p && o.kind == b.kind && o.complete).count() < 2 {
                continue;
            }
            for r in &k.research {
                let cost = match g.check_research(b.id, &r.id) {
                    Ok((_, _, cost)) => cost,
                    Err(Refusal::CantAfford) => {
                        let done = g.player(p).research.get(&r.id).copied().unwrap_or(0);
                        Cost { matter: r.cost.matter + r.cost_per_level.matter * done, energy: r.cost.energy + r.cost_per_level.energy * done }
                    }
                    Err(_) => continue,
                };
                let improves = |u: usize| crate::planner::improves(g, u, &r.id);
                let benefit = army.iter().filter(|(u, _)| improves(*u)).map(|(_, s)| *s).sum::<u32>();
                let value = benefit as f64 / (cost.matter + cost.energy).max(1) as f64;
                if benefit > 0 {
                    can.push((value, b.id, r.id.clone(), cost));
                }
            }
        }
        // (Of two as good, the one that comes first.)
        can.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, b, id, cost) in can {
            if self.afford(g, cost) {
                let _ = g.queue_research(b, &id);
                return;
            }
            let improved: u32 = g.world.units.iter().filter(|u| u.owner == p && g.units[u.kind].gather.is_empty() && crate::planner::improves(g, u.kind, &id)).map(|u| crate::planner::worth(g, u.kind)).sum();
            let worth_it = improved >= (cost.matter + cost.energy) * economy::SAVE_AT;
            // (No matter's kept back for one that's short of energy: it has other
            // uses till that's in, and there are to be workers on energy, if there's a building to
            // gather it with. (None goes up for a research alone.) A side with 10,000 in the bank
            // and every place empty waited two and a half minutes for 150 that nobody was getting.
            // What energy there is does wait for it, if more's being gathered, or units that want
            // it too take it as it comes: with three workers on it for a person's four Hatcheries,
            // one research was got under way in four minutes, and with this five.)
            if g.spendable(p).1 < (cost.energy + self.reserve.energy) as u64 {
                self.economy.energy_wanted = true;
                let coming = || self.rooms(g, Resource::Energy) > 0 && g.jobs.iter().any(|(id, r)| *r == Resource::Energy && g.world.unit(*id).is_some_and(|u| u.owner == p));
                if worth_it && coming() {
                    self.reserve.energy += cost.energy;
                    return;
                }
                continue;
            }
            if worth_it {
                self.reserve = Cost { matter: self.reserve.matter + cost.matter, energy: self.reserve.energy + cost.energy };
                return;
            }
        }
    }

    /// How much supply there is of a unit, in halves, with what's being made and what has
    /// turned into something else since.
    fn supply_of(&self, g: &Game, kind: usize) -> u32 {
        let of = |k: usize| g.count_units(self.player, k) as u32 * g.units[k].supply2.max(1);
        // (One that's switched form for now is still what it was made as.)
        let others = (0..g.units.len()).filter(|&k| k != kind && self.trained_as[k] == kind).map(|k| g.count_units(self.player, k) as u32 * g.units[kind].supply2.max(1)).sum::<u32>();
        others + of(kind) + self.plan.changes.iter().filter(|c| c.0 == kind).map(|c| of(c.1)).sum::<u32>()
    }

    /// Trains the army in the plan's proportions: each free production slot takes
    /// the unit furthest below its share that the building can make now.
    ///
    /// With `keep_worker_slot`, a main building with several slots keeps one for a
    /// worker, so the army doesn't crowd the economy out.
    fn train_army(&mut self, g: &mut Game, keep_worker_slot: bool) {
        let p = self.player;
        let worker_kind = self.plan.worker;
        let mut shares: Vec<(usize, u32)> = self.plan.army.clone();
        // (What still waits on a building has its share in the plan so that that's put up. The
        // rest keep to their shares of each other meanwhile.)
        if self.only.is_none() && shares.iter().any(|s| self.makeable(g, s.0)) {
            shares.retain(|s| self.makeable(g, s.0));
        }
        if shares.is_empty() {
            return;
        }
        let total_share: u32 = shares.iter().map(|s| s.1).sum();
        let builders: Vec<u32> = g.buildings.iter().filter(|b| b.owner == p && b.complete && !g.building_kinds[b.kind].trains.is_empty() && self.runs(b.id)).map(|b| b.id).collect();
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
                let have: Vec<u32> = shares.iter().map(|(k, _)| self.supply_of(g, *k)).collect();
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
                    let over = have[i] as i64 * total_share as i64 - *share as i64 * total as i64;
                    // (What can't fight by itself waits for as much of the rest as goes with it.)
                    let own = g.units[*k].supply2.max(1);
                    if !crate::intel::fights(g, *k) && (have[i] + own) as i64 * total_share as i64 > *share as i64 * (total + own) as i64 {
                        continue;
                    }
                    // (Only while something that's wanted can be made: with the army's
                    // proper units still waiting on their buildings, what can be made
                    // is made.)
                    if !shares.iter().enumerate().any(|(j, (kj, sj))| j != i && have[j] as i64 * total_share as i64 <= *sj as i64 * total as i64 && self.makeable(g, *kj)) {
                        order.push((over, *k));
                        continue;
                    }
                    // (The army keeps to its proportions: a building doesn't go on
                    // making a unit there's already more than its share of, just
                    // because that's all it can make.)
                    if over > (g.units[*k].supply2.max(1) * total_share) as i64 {
                        continue;
                    }
                    order.push((over, *k));
                }
                order.sort();
                // Take the first that can be paid for. One that's short of matter is
                // waited for, so cheap units don't starve dear ones; one that's short
                // only of energy is passed over.
                // (Tried and left out, 2026-12-23: holding back what the unit furthest below its
                // share costs, over all the places that are free, while it waits for matter in
                // one of them. 51.5 +-1.3% of 336 matches, with no more rares made.)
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
                // Nothing this building can make is wanted and payable. Rather than
                // stand idle it makes the best of the rest (more of the army's units
                // than their share, or another that's some use against what the
                // enemy has), but only out of what's to spare: enough is left
                // over to pay for any unit that is wanted, in matter and in energy.
                if pick.is_none() {
                    // (What's wanted: units below their share that some building
                    // with a free slot could be making now, but for the money.)
                    let free: Vec<u32> = g
                        .buildings
                        .iter()
                        .filter(|o| o.owner == p && o.complete && self.runs(o.id) && o.queue.len() + o.active.len() < g.building_kinds[o.kind].slots as usize)
                        .map(|o| o.id)
                        .collect();
                    let reserve = shares
                        .iter()
                        .enumerate()
                        .filter(|(i, (k, share))| have[*i] as i64 * total_share as i64 <= *share as i64 * total as i64 && free.iter().any(|&o| matches!(g.check_train(o, *k), Ok(_) | Err(Refusal::CantAfford))))
                        .fold(Cost { matter: 0, energy: 0 }, |r, (_, (k, _))| Cost { matter: r.matter.max(g.units[*k].cost.matter), energy: r.energy.max(g.units[*k].cost.energy) });
                    let ranked: Vec<(usize, f64)> = self.composer.as_ref().map_or(Vec::new(), |c| c.ranked.clone());
                    let best = ranked.first().map_or(0.0, |r| r.1);
                    let spare = |k: usize| {
                        let c = g.units[k].cost;
                        let with = Cost { matter: c.matter + reserve.matter, energy: if c.energy > 0 { c.energy + reserve.energy } else { 0 } };
                        g.units[k].supply2 <= room && g.check_train(b, k).is_ok() && self.afford(g, with)
                    };
                    // (What can't fight by itself is never made beyond its share: a chapel
                    // alone went on to 18 healers for 30 soldiers, where 4 was its share.)
                    let fighter = |k: usize| crate::intel::fights(g, k) && g.units[k].gather.is_empty() && g.units[k].supply_provided2 == 0;
                    pick = ranked.iter().filter(|(k, eff)| *eff * 4.0 >= best && fighter(*k) && spare(*k)).map(|r| r.0).next();
                    if pick.is_none() && ranked.is_empty() {
                        pick = shares.iter().map(|s| s.0).find(|k| fighter(*k) && spare(*k));
                    }
                    if pick.is_none() && self.only.is_some() {
                        pick = self.unranked_here(g, b).into_iter().find(|k| fighter(*k) && spare(*k));
                    }
                }
                let Some(k) = pick else { break };
                if g.queue_train(b, k, None).is_err() {
                    break;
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
