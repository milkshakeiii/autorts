//! The world: units on the map, stepped at a fixed 24 ticks a second.
//!
//! Stage 2 covers movement: move orders, paths around terrain by movement type,
//! group arrival, and pushing apart so units don't stack. Everything is whole-number
//! arithmetic on sub-pixel positions, stepped in an order that depends on nothing
//! but the units and the tick, so the same orders always give the same positions.

use crate::data::{Faction, Movement, Unit as UnitDef};
use crate::map::Map;
use crate::rng::Rng;
use crate::jump::{Hop, Jump, Leaps, takeoff};
use crate::terrain::{FAR, FLY, Field, Layer, NEIGHBOURS, Next, Pos, SUB, TILE, CLIMB, SWIM, WALK, field_at, onward, short_of_lines};

/// Ticks per simulated second.
pub const TICKS_PER_SECOND: u32 = 24;

/// What the movement code needs to know about a type of unit.
#[derive(Clone, Debug)]
pub struct UnitKind {
    pub id: String,
    pub name: String,
    /// Sub-pixels.
    pub radius: i32,
    /// Sub-pixels per tick.
    pub speed: i32,
    pub mask: u8,
    /// Index into the world's layers.
    pub layer: usize,
    /// How its sprite jumps a cliff, for a climber.
    pub leaps: Leaps,
}

impl UnitKind {
    pub fn from_def(d: &UnitDef) -> UnitKind {
        let mut mask = 0;
        for m in &d.movement {
            mask |= match m {
                Movement::Walk => WALK,
                Movement::Climb => CLIMB,
                Movement::Swim => SWIM,
                Movement::Fly => FLY,
            };
        }
        // Tiles a second → sub-pixels a tick, rounded once here.
        let speed = (d.speed * (TILE as f64) / TICKS_PER_SECOND as f64).round() as i32;
        // Its circle is its sprite's (Henry, 2026-12-11: radius per unit, from "The sprite").
        let form = crate::art::form(&d.sprite, mask & FLY != 0);
        UnitKind { id: d.id.clone(), name: d.name.clone(), radius: form.radius as i32 * SUB, speed, mask, layer: 0, leaps: form.leaps }
    }

    pub fn flies(&self) -> bool {
        self.mask & FLY != 0
    }

    /// How many tiles round the one it stands on must be open for it (`Layer`): none
    /// for a circle less than a tile across, one for one up to two tiles across, and so on.
    pub fn clearance(&self) -> i32 {
        (self.radius + TILE / 2) / TILE
    }

    /// Too big for one-tile gaps.
    pub fn wide(&self) -> bool {
        self.clearance() > 0
    }

    /// How far its middle is from a building or a node when it's right up against it: its
    /// radius, and a pixel. One a tile wide or more, on the ground, can't stand on a tile
    /// that has something blocked within `clearance` of it, so the edge of the next is as
    /// near as it gets.
    pub fn against(&self) -> i32 {
        self.radius.max(if self.flies() { 0 } else { self.clearance() * TILE }) + SUB
    }
}

#[derive(Clone, Debug)]
struct Order {
    target: Pos,
    /// The flow field it follows; fliers fly straight and have none.
    flow: Option<usize>,
    group: u32,
    /// Close enough to the target to stop, in sub-pixels.
    arrive: i64,
}

/// How a unit stands among its own side's units when those that overlap are pushed
/// apart (`World::separate`). The game sets it each tick, for workers that gather
/// standing at a node, each at a place of its own there (`Game::spots`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Footing {
    /// Pushed and pushing, as everything else.
    #[default]
    Solid,
    /// Walking to its place at a node.
    Bound,
    /// Standing at a node, gathering.
    Placed,
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: u32,
    pub kind: usize,
    pub owner: u8,
    pub pos: Pos,
    order: Option<Order>,
    waypoint: Option<Pos>,
    waypoint_tile: (i32, i32),
    /// The jump it makes from its waypoint, if that's where one takes off.
    ahead: Option<Hop>,
    /// Where it was a tick ago, and how long others have kept it from getting to the edge it
    /// jumps from.
    was: Pos,
    kept: u32,
    /// The jump it's in the middle of (`crate::jump`).
    pub jump: Option<Jump>,
    stuck: u32,
    /// The group whose move order this unit finished, for chain arrival.
    arrived_group: Option<u32>,
    /// Set aside: the world neither moves it nor pushes it, and the game neither
    /// draws it nor lets it be targeted (a worker inside a Refinery). Not the same as
    /// invisibility, which is the game's (`Game::invisible`).
    pub hidden: bool,
    /// Its speed, as a percentage of its kind's (stim, slow and research change it).
    pub speed_percent: u32,
    pub footing: Footing,
    /// Standing still to strike or cast (`combat::Fighter::rooted`), which the game sets
    /// each tick: the world doesn't move it, though its order waits, and it gives way to
    /// others as a stopped unit does. (Not at all, *Claude's proposal* M2, made walls of
    /// units shooting: those behind queued up in a line, and a Lurker that left 8 Marines
    /// of 8 standing left 2.)
    pub rooted: bool,
}

impl Unit {
    pub fn is_moving(&self) -> bool {
        self.order.is_some()
    }

    pub fn target(&self) -> Option<Pos> {
        self.order.as_ref().map(|o| o.target)
    }

    /// Where it goes on from: where it is, or where it comes down if it's in a jump.
    fn foot(&self) -> Pos {
        self.jump.map_or(self.pos, |j| j.out)
    }

    /// What's kept of its walk besides its place and where it's been ordered:
    /// the place it's making for next, how long it's been stuck, and how near
    /// its order's end it must come. For checks that two matches went the
    /// same way (`bot::mirror`), which nothing else needs these for.
    pub fn walk(&self) -> (Option<Pos>, u32, Option<i64>) {
        (self.waypoint, self.stuck, self.order.as_ref().map(|o| o.arrive))
    }
}

#[derive(Clone)]
struct Flow {
    layer: usize,
    goal: (i32, i32),
    field: Field,
    users: u32,
    last_used: u64,
}

const MAX_FLOWS: usize = 64;
/// How near the end of a walk right up to something is.
pub const CLOSE: i64 = 4 * SUB as i64;
/// Spatial grid cell size, in tiles, at least.
const CELL_TILES: i32 = 2;
/// Mixed with the tick to draw which way round different players' units are
/// pushed apart.
const PUSH_ORDER_SEED: u64 = 0x7075_7368;

#[derive(Clone)]
pub struct World {
    pub map: Map,
    pub layers: Vec<Layer>,
    /// The layer the smallest walker goes by, which the bots measure the map with (the ways from
    /// base to base, the ways in, where to stand). It's always there, whether or not any kind
    /// in the match walks by it.
    pub walk: usize,
    pub kinds: Vec<UnitKind>,
    /// Kept in id order.
    pub units: Vec<Unit>,
    pub tick: u64,
    flows: Vec<Option<Flow>>,
    next_id: u32,
    next_group: u32,
    cells: Vec<Vec<u32>>,
    cells_w: i32,
    /// The cells' size, in tiles.
    cell_tiles: i32,
    /// Tiles taken by buildings.
    blocked: Vec<bool>,
    /// The middle of where each player starts, player 1's first (none on a
    /// field with no starts): which of two tiles as good as each other is a
    /// player's own.
    pub homes: Vec<Pos>,
}

impl World {
    pub fn new(map: Map, mut kinds: Vec<UnitKind>) -> World {
        let mut layers: Vec<Layer> = Vec::new();
        for k in kinds.iter_mut() {
            let (mask, clear) = (k.mask, if k.flies() { 0 } else { k.clearance() });
            k.layer = match layers.iter().position(|l| l.mask == mask && l.clear == clear) {
                Some(i) => i,
                None => {
                    layers.push(Layer::new(&map, mask, clear));
                    layers.len() - 1
                }
            };
        }
        let walk = layers.iter().position(|l| l.mask == WALK && l.clear == 0).unwrap_or_else(|| {
            layers.push(Layer::new(&map, WALK, 0));
            layers.len() - 1
        });
        let map_tiles = map.width() * map.height();
        // Cells wide enough that two units touching are never more than a cell apart.
        let biggest = kinds.iter().map(|k| k.radius).max().unwrap_or(0);
        let cell_tiles = CELL_TILES.max((2 * biggest + TILE - 1) / TILE);
        let cells_w = (map.width() as i32 + cell_tiles - 1) / cell_tiles;
        let cells_h = (map.height() as i32 + cell_tiles - 1) / cell_tiles;
        World {
            map,
            layers,
            walk,
            kinds,
            units: Vec::new(),
            tick: 0,
            flows: Vec::new(),
            next_id: 1,
            next_group: 1,
            cells: vec![Vec::new(); (cells_w * cells_h) as usize],
            cells_w,
            cell_tiles,
            blocked: vec![false; map_tiles],
            homes: Vec::new(),
        }
    }

    /// A world with every unit type of the given factions.
    pub fn with_factions(map: Map, factions: &[&Faction]) -> World {
        let kinds = factions.iter().flat_map(|f| f.units.iter().map(UnitKind::from_def)).collect();
        World::new(map, kinds)
    }

    pub fn kind_index(&self, id: &str) -> Option<usize> {
        self.kinds.iter().position(|k| k.id == id)
    }

    /// Puts a unit on the map, moved to the nearest tile it can stand on.
    pub fn spawn(&mut self, kind: usize, owner: u8, pos: Pos) -> u32 {
        let layer = &self.layers[self.kinds[kind].layer];
        // (Nothing stands exactly on the line between two tiles: a unit put
        // on one starts a sub-pixel toward the middle of the map.)
        let middle = Pos::new(self.map.width() as i32 * TILE / 2, self.map.height() as i32 * TILE / 2);
        let pos = short_of_lines(middle, pos);
        let pos = if layer.open_at(pos) { pos } else { layer.open_near(pos, &[]).map(|(x, y)| Pos::tile_center(x, y)).unwrap_or(pos) };
        let id = self.next_id;
        self.next_id += 1;
        self.units.push(Unit {
            id,
            kind,
            owner,
            pos,
            order: None,
            waypoint: None,
            waypoint_tile: (-1, -1),
            ahead: None,
            was: pos,
            kept: 0,
            jump: None,
            stuck: 0,
            arrived_group: None,
            hidden: false,
            speed_percent: 100,
            footing: Footing::Solid,
            rooted: false,
        });
        id
    }

    /// Turns a unit into another kind (a Siege Tank sieging, a Hydralisk becoming a
    /// Lurker). It stops, and moves to the nearest tile its new kind can stand on:
    /// of two as near and as near the middle of the map, the one nearer its player's
    /// start. (It was the first by the compass, so a unit on the map's diagonal that
    /// turned into a bigger one stepped one way and its twin the other, 2026-12-23.)
    pub fn set_kind(&mut self, id: u32, kind: usize) {
        let Some(i) = self.index_of(id) else { return };
        self.release(i);
        // (Nothing changes kind in a jump of its own accord: `Game::check_ability`.)
        self.units[i].pos = self.units[i].foot();
        self.units[i].jump = None;
        self.units[i].kind = kind;
        let layer = &self.layers[self.kinds[kind].layer];
        let pos = self.units[i].pos;
        if self.kinds[kind].mask != 0
            && !layer.open_at(pos)
            && let Some((x, y)) = layer.open_near_of(pos, &[], self.home(self.units[i].owner))
        {
            self.units[i].pos = Pos::tile_center(x, y);
        }
    }

    /// The middle of where a player starts, if they start anywhere.
    fn home(&self, owner: u8) -> Option<Pos> {
        self.homes.get((owner as usize).wrapping_sub(1)).copied()
    }

    /// Puts a unit down somewhere else at once, and it stops.
    pub fn place(&mut self, id: u32, pos: Pos) {
        let Some(i) = self.index_of(id) else { return };
        self.release(i);
        self.units[i].jump = None;
        self.units[i].pos = pos;
    }

    /// Where a unit would land if it went straight to a place no further off than `range`:
    /// there, or as far toward it as it can go. It lands only where it could walk (or fly)
    /// to from where it is; where it can't stand there, on the nearest tile it can. None if
    /// that's no further than a tile.
    pub fn landing(&self, id: u32, to: Pos, range: i64) -> Option<Pos> {
        let u = self.unit(id)?;
        let layer = &self.layers[self.kinds[u.kind].layer];
        let from = u.pos;
        let (hx, hy) = from.tile();
        let home = layer.ground(hx, hy)?;
        let (w, h) = (layer.w * TILE, layer.h * TILE);
        let d = from.dist(to);
        let to = if d > range {
            Pos::new(from.x + ((to.x - from.x) as i64 * range / d) as i32, from.y + ((to.y - from.y) as i64 * range / d) as i32)
        } else {
            to
        };
        // (Nothing stands exactly on the line between two tiles.)
        let to = short_of_lines(from, Pos::new(to.x.clamp(0, w - 1), to.y.clamp(0, h - 1)));
        let same = |x: i32, y: i32| layer.ground(x, y) == Some(home);
        let (tx, ty) = to.tile();
        let spot = if same(tx, ty) {
            to
        } else {
            let r = (range / TILE as i64) as i32 + 1;
            let middle = Pos::new(w / 2, h / 2);
            (hy - r..=hy + r)
                .flat_map(|y| (hx - r..=hx + r).map(move |x| (x, y)))
                .filter(|&(x, y)| same(x, y))
                .map(|(x, y)| (Pos::tile_center(x, y), x, y))
                .filter(|(p, _, _)| p.dist2(from) <= range * range)
                // (Of several as near, the least far for it, then the nearest the middle of
                // the map: nothing by the compass.)
                .min_by_key(|&(p, x, y)| (p.dist2(to), p.dist2(from), p.dist2(middle), y, x))?
                .0
        };
        (spot.dist(from) >= TILE as i64).then_some(spot)
    }

    /// Takes a unit off the map.
    pub fn despawn(&mut self, id: u32) {
        if let Some(i) = self.index_of(id) {
            self.release(i);
            self.units.remove(i);
        }
    }

    pub fn unit_mut(&mut self, id: u32) -> Option<&mut Unit> {
        self.index_of(id).map(|i| &mut self.units[i])
    }

    /// Whether a building stands on a tile.
    pub fn is_blocked(&self, tx: i32, ty: i32) -> bool {
        tx < 0 || ty < 0 || tx >= self.map.width() as i32 || ty >= self.map.height() as i32
            || self.blocked[(ty * self.map.width() as i32 + tx) as usize]
    }

    /// Marks a rectangle of tiles as taken by a building (or freed), then rebuilds
    /// where everything can go, re-plans every path in use, and moves ground units
    /// out of the way.
    pub fn set_blocked(&mut self, x: i32, y: i32, w: i32, h: i32, on: bool) {
        let mw = self.map.width() as i32;
        for ty in y..y + h {
            for tx in x..x + w {
                if tx >= 0 && ty >= 0 && tx < mw && ty < self.map.height() as i32 {
                    self.blocked[(ty * mw + tx) as usize] = on;
                }
            }
        }
        for l in self.layers.iter_mut() {
            l.reblock(&self.map, &self.blocked, (x, y, w, h));
        }
        // A path whose goal is now taken makes for the open tile nearest it, and of several
        // as near, the one nearest the units on it, as when they were sent (`open_near`).
        // (With none given, two as near that were also as near the middle of the map went
        // by the compass: a goal on the map's diagonal, its tiles east and south as good
        // as each other, went east for one side and north for its twin, 2026-12-20.)
        let mut on: Vec<Vec<Pos>> = vec![Vec::new(); self.flows.len()];
        for u in &self.units {
            if let Some(fi) = u.order.as_ref().and_then(|o| o.flow) {
                on[fi].push(u.pos);
            }
        }
        for (fi, slot) in self.flows.iter_mut().enumerate() {
            let Some(f) = slot else { continue };
            if f.users == 0 {
                *slot = None;
                continue;
            }
            let layer = &self.layers[f.layer];
            let (gx, gy) = (f.goal.0.clamp(0, layer.w - 1), f.goal.1.clamp(0, layer.h - 1));
            if let Some(goal) = layer.open_near(Pos::tile_center(gx, gy), &on[fi]) {
                f.goal = goal;
            }
            f.field.start(layer, f.goal);
        }
        for u in self.units.iter_mut() {
            let layer = &self.layers[self.kinds[u.kind].layer];
            // (One in a jump sees to it when it lands.)
            if !u.hidden
                && u.jump.is_none()
                && !layer.open_at(u.pos)
                && let Some((nx, ny)) = layer.open_near_of(u.pos, &[], self.homes.get((u.owner as usize).wrapping_sub(1)).copied())
            {
                u.pos = Pos::tile_center(nx, ny);
            }
            u.waypoint = None;
        }
    }

    pub fn unit(&self, id: u32) -> Option<&Unit> {
        self.units.binary_search_by_key(&id, |u| u.id).ok().map(|i| &self.units[i])
    }

    fn index_of(&self, id: u32) -> Option<usize> {
        self.units.binary_search_by_key(&id, |u| u.id).ok()
    }

    fn flow_for(&mut self, layer: usize, goal: (i32, i32)) -> usize {
        let tick = self.tick;
        if let Some(i) = self.flows.iter().position(|f| f.as_ref().is_some_and(|f| f.layer == layer && f.goal == goal)) {
            let f = self.flows[i].as_mut().unwrap();
            f.users += 1;
            f.last_used = tick;
            return i;
        }
        let begun = |mut field: Field| {
            field.start(&self.layers[layer], goal);
            Some(Flow { layer, goal, field, users: 1, last_used: tick })
        };
        if let Some(i) = self.flows.iter().position(|f| f.is_none()) {
            self.flows[i] = begun(Field::default());
            return i;
        }
        if self.flows.len() >= MAX_FLOWS {
            // Reuse the least recently used field that nobody follows.
            let free = self
                .flows
                .iter()
                .enumerate()
                .filter_map(|(i, f)| f.as_ref().filter(|f| f.users == 0).map(|f| (f.last_used, i)))
                .min();
            if let Some((_, i)) = free {
                let old = self.flows[i].take().map_or_else(Field::default, |f| f.field);
                self.flows[i] = begun(old);
                return i;
            }
        }
        self.flows.push(begun(Field::default()));
        self.flows.len() - 1
    }

    fn release(&mut self, i: usize) {
        if let Some(o) = self.units[i].order.take()
            && let Some(fi) = o.flow
            && let Some(f) = self.flows[fi].as_mut()
        {
            f.users = f.users.saturating_sub(1);
        }
        self.units[i].waypoint = None;
        self.units[i].stuck = 0;
    }

    /// Orders units to move to a point, as one group. Units that can't stand
    /// there make for the open tile nearest the point, and of several as near,
    /// the one that's least far for the group (`Layer::open_near`).
    pub fn order_move(&mut self, ids: &[u32], target: Pos) {
        let group = self.next_group;
        self.next_group += 1;
        let idx: Vec<usize> = ids.iter().filter_map(|&id| self.index_of(id)).collect();
        if idx.is_empty() {
            return;
        }
        // The group stops in a rough circle around the target, sized to fit it.
        let n = idx.len() as i64;
        let r_avg = idx.iter().map(|&i| self.kinds[self.units[i].kind].radius as i64).sum::<i64>() / n;
        let side = crate::terrain::isqrt(n as u64) as i64 + if (crate::terrain::isqrt(n as u64) as i64).pow(2) < n { 1 } else { 0 };
        let arrive = ((2 * r_avg + 2 * SUB as i64) * side / 2).max(8 * SUB as i64);
        let from: Vec<Pos> = idx.iter().map(|&i| self.units[i].pos).collect();
        // (The tile to make for, layer by layer: worked out once for the group.)
        let mut goals: Vec<Option<Option<(i32, i32)>>> = vec![None; self.layers.len()];
        for i in idx {
            self.release(i);
            let kind = &self.kinds[self.units[i].kind];
            let layer_i = kind.layer;
            if kind.flies() {
                self.units[i].order = Some(Order { target, flow: None, group, arrive });
                continue;
            }
            // (One that can't move has nowhere open to it, and finding that out is a look over
            // the whole map. One that's dug in and told to attack what it can't hit asks every
            // tick: 18 of them in a tried fight took half a second and more.)
            if kind.mask == 0 {
                continue;
            }
            let Some(goal) = *goals[layer_i].get_or_insert_with(|| self.layers[layer_i].open_near(target, &from)) else { continue };
            // (The place itself, where it's in the tile made for or on its edge.)
            let within = |v: i32, tile: i32| v >= tile * TILE && v <= (tile + 1) * TILE;
            let t = if within(target.x, goal.0) && within(target.y, goal.1) { target } else { Pos::tile_center(goal.0, goal.1) };
            let fi = self.flow_for(layer_i, goal);
            let (ux, uy) = self.units[i].foot().tile();
            let layer = &self.layers[layer_i];
            let reachable = field_at(layer, self.flows[fi].as_mut().unwrap().field.reach(layer, ux, uy), ux, uy) != FAR;
            self.units[i].order = Some(Order { target: t, flow: Some(fi), group, arrive });
            if !reachable {
                // Nowhere to go: drop the order.
                self.release(i);
            }
        }
    }

    /// Moves one unit at a point: straight there when it can walk there in a line
    /// (as when chasing a nearby target), or along a flow field otherwise.
    pub fn order_chase(&mut self, id: u32, target: Pos) {
        let Some(i) = self.index_of(id) else { return };
        let kind = &self.kinds[self.units[i].kind];
        let layer = &self.layers[kind.layer];
        let pos = self.units[i].foot();
        if kind.flies() || (pos.dist2(target) < (12 * TILE as i64).pow(2) && layer.open_at(target) && layer.line_open(pos, target)) {
            self.release(i);
            let group = self.next_group;
            self.next_group += 1;
            self.units[i].order = Some(Order { target, flow: None, group, arrive: CLOSE });
        } else {
            self.order_move(&[id], target);
        }
    }

    /// Moves one unit right up to a point, by whatever way: as `order_chase`, but the
    /// last of the way counts too when it has to go round something.
    pub fn order_up_to(&mut self, id: u32, target: Pos) {
        self.order_chase(id, target);
        if let Some(i) = self.index_of(id)
            && let Some(o) = self.units[i].order.as_mut()
        {
            o.arrive = CLOSE;
        }
    }

    /// Stops units where they are.
    pub fn order_stop(&mut self, ids: &[u32]) {
        for &id in ids {
            if let Some(i) = self.index_of(id) {
                self.release(i);
            }
        }
    }

    fn arrive(&mut self, i: usize) {
        let group = self.units[i].order.as_ref().map(|o| o.group);
        self.release(i);
        self.units[i].arrived_group = group;
    }

    /// The point a ground unit heads for next: the farthest tile down its flow field
    /// that it can see in a straight line, or the target itself; or where it takes off, when
    /// the next of its way is a jump from the tile it's on (`Unit::ahead`).
    fn waypoint(&mut self, i: usize) -> Pos {
        let u = &self.units[i];
        let o = u.order.as_ref().unwrap();
        let fi = o.flow.unwrap();
        let target = o.target;
        let tile = u.pos.tile();
        if let Some(wp) = u.waypoint
            && u.waypoint_tile == tile
            && u.pos.dist2(wp) > (2 * SUB as i64).pow(2)
        {
            return wp;
        }
        let layer = &self.layers[self.kinds[u.kind].layer];
        let flow = self.flows[fi].as_mut().unwrap();
        let dist = flow.field.reach(layer, tile.0, tile.1);
        let mut best = None;
        let (mut x, mut y) = tile;
        let mut reached_goal = tile == flow.goal;
        for _ in 0..10 {
            let (nx, ny) = match onward(layer, dist, x, y, &[target, u.pos], 0) {
                Some(Next::Step(t)) => t,
                Some(Next::Jump(hop)) if (x, y) == tile => {
                    let kind = &self.kinds[u.kind];
                    let wp = takeoff(&hop, kind.leaps.of(&hop.crossing), layer.clear, u.pos);
                    let u = &mut self.units[i];
                    (u.waypoint, u.waypoint_tile, u.ahead) = (Some(wp), tile, Some(hop));
                    return wp;
                }
                // (It walks to the edge first.)
                Some(Next::Jump(_)) | None => break,
            };
            (x, y) = (nx, ny);
            let c = Pos::tile_center(x, y);
            if best.is_none() || layer.line_open(u.pos, c) {
                best = Some(c);
            } else {
                break;
            }
            if (x, y) == flow.goal {
                reached_goal = true;
                break;
            }
        }
        let wp = if reached_goal && layer.line_open(u.pos, target) {
            target
        } else {
            best.unwrap_or(target)
        };
        let u = &mut self.units[i];
        (u.waypoint, u.waypoint_tile, u.ahead) = (Some(wp), tile, None);
        wp
    }

    /// Takes a unit through the next tick of its jump.
    fn go_on_jumping(&mut self, i: usize) {
        let u = &mut self.units[i];
        let Some(j) = u.jump.as_mut() else { return };
        j.ticks += 1;
        u.pos = j.at();
        if j.over() {
            u.pos = j.out;
            (u.jump, u.waypoint, u.stuck) = (None, None, 0);
            // (A building may have gone up there.)
            let layer = &self.layers[self.kinds[u.kind].layer];
            let (pos, owner) = (u.pos, u.owner);
            if !layer.open_at(pos)
                && let Some((x, y)) = layer.open_near_of(pos, &[], self.home(owner))
            {
                self.units[i].pos = Pos::tile_center(x, y);
            }
        }
    }

    /// Advances the world one tick.
    pub fn step(&mut self) {
        self.tick += 1;
        for i in 0..self.units.len() {
            if self.units[i].jump.is_some() {
                self.go_on_jumping(i);
                continue;
            }
            let Some(o) = self.units[i].order.as_ref() else { continue };
            if self.units[i].hidden || self.units[i].rooted {
                continue;
            }
            let (target, arrive, direct) = (o.target, o.arrive, o.flow.is_none());
            let kind = &self.kinds[self.units[i].kind];
            let (flies, layer_i) = (kind.flies(), kind.layer);
            let speed = kind.speed as i64 * self.units[i].speed_percent as i64 / 100;
            if speed == 0 {
                continue;
            }
            let pos = self.units[i].pos;
            let d = pos.dist(target);
            if d <= arrive {
                self.arrive(i);
                continue;
            }
            let wp = if flies || direct { target } else { self.waypoint(i) };
            let (vx, vy) = ((wp.x - pos.x) as i64, (wp.y - pos.y) as i64);
            let len = pos.dist(wp);
            // At the edge, or as near it as this one can stand: over it goes. So does one that
            // others have kept from the edge for a quarter of a second, from where it is: units
            // standing there to shoot would keep all those behind them down.
            let ahead = self.units[i].ahead.filter(|_| !flies && !direct);
            let u = &mut self.units[i];
            u.kept = if ahead.is_some() && pos.dist(u.was) * 2 < speed { u.kept + 1 } else { 0 };
            u.was = pos;
            if let Some(hop) = ahead
                && (len <= speed || self.units[i].kept > TICKS_PER_SECOND / 4 || !self.layers[layer_i].line_open(pos, wp))
            {
                let kind = &self.kinds[self.units[i].kind];
                let leap = kind.leaps.of(&hop.crossing);
                self.units[i].jump = Some(Jump::new(&hop, leap, self.layers[layer_i].clear, pos, speed));
                self.go_on_jumping(i);
                continue;
            }
            if len == 0 {
                self.units[i].waypoint = None;
                continue;
            }
            let (mx, my) = if len <= speed { (vx, vy) } else { (vx * speed / len, vy * speed / len) };
            let layer = &self.layers[layer_i];
            let tries = [Pos::new(pos.x + mx as i32, pos.y + my as i32), Pos::new(pos.x + mx as i32, pos.y), Pos::new(pos.x, pos.y + my as i32)];
            let new = tries.into_iter().map(|p| short_of_lines(pos, p)).find(|&p| layer.can_move(pos, p)).unwrap_or(pos);
            self.units[i].pos = new;
            // Stuck: barely closer after a tick of trying.
            let progress = d - new.dist(target);
            let u = &mut self.units[i];
            if progress * 4 < speed {
                u.stuck += 1;
            } else {
                u.stuck = u.stuck.saturating_sub(2);
            }
            if (u.stuck > TICKS_PER_SECOND && d < arrive * 3) || u.stuck > 4 * TICKS_PER_SECOND {
                self.arrive(i);
            }
        }
        self.separate();
    }

    /// Pushes overlapping units apart. Ground units only push ground units, and
    /// fliers only fliers. A moving unit that bumps a groupmate who has already
    /// arrived, near the target, arrives too.
    ///
    /// One player's own units are pushed apart first, in the order they were made,
    /// and units of different players after, in that order or the other way round
    /// as drawn each tick. (All in one pass, the pairs within whichever side was
    /// made second always came last, and the side made first won about two even
    /// melee fights in three.) The draw comes from the tick alone, so a match still
    /// plays out the same way every time.
    ///
    /// A unit's neighbours are taken in the order they were made as well, and not
    /// by where they stand. (Taken cell by cell they came north-west first, so a
    /// unit was pushed clear of its south-eastern neighbours last, and a fight
    /// came out differently turned half way round: of 200 between two blocks of
    /// twelve Zerglings, one the other's image, the western block won 150 and the
    /// eastern 45. Now every one of them is a draw.)
    fn separate(&mut self) {
        for c in self.cells.iter_mut() {
            c.clear();
        }
        let cell_sub = self.cell_tiles * TILE;
        let cells_w = self.cells_w;
        let cells_h = self.cells.len() as i32 / cells_w;
        let cell_of = move |p: Pos| {
            let cx = p.x.div_euclid(cell_sub).clamp(0, cells_w - 1);
            let cy = p.y.div_euclid(cell_sub).clamp(0, cells_h - 1);
            (cx, cy)
        };
        for (i, u) in self.units.iter().enumerate() {
            if u.hidden {
                continue;
            }
            let (cx, cy) = cell_of(u.pos);
            self.cells[(cy * self.cells_w + cx) as usize].push(i as u32);
        }
        let mut arrivals = Vec::new();
        // Pairs of different players' units near each other, kept for after.
        let mut across: Vec<(u32, u32)> = Vec::new();
        // The units made after this one that are near it, in the order made.
        let mut near: Vec<u32> = Vec::new();
        for i in 0..self.units.len() {
            if self.units[i].hidden {
                continue;
            }
            let (cx, cy) = cell_of(self.units[i].pos);
            near.clear();
            for ny in (cy - 1).max(0)..=(cy + 1).min(cells_h - 1) {
                for nx in (cx - 1).max(0)..=(cx + 1).min(self.cells_w - 1) {
                    let cell = (ny * self.cells_w + nx) as usize;
                    near.extend(self.cells[cell].iter().filter(|&&j| j as usize > i));
                }
            }
            near.sort_unstable();
            for &j in &near {
                let j = j as usize;
                if self.units[i].owner == self.units[j].owner {
                    self.push_apart(i, j, &mut arrivals);
                } else {
                    across.push((i as u32, j as u32));
                }
            }
        }
        if Rng::new(self.tick ^ PUSH_ORDER_SEED).below(2) == 1 {
            across.reverse();
        }
        for (i, j) in across {
            self.push_apart(i as usize, j as usize, &mut arrivals);
        }
        for i in arrivals {
            if self.units[i].order.is_some() {
                self.arrive(i);
            }
        }
    }

    fn push_apart(&mut self, i: usize, j: usize, arrivals: &mut Vec<usize>) {
        let (ki, kj) = (&self.kinds[self.units[i].kind], &self.kinds[self.units[j].kind]);
        if ki.flies() != kj.flies() {
            return;
        }
        // One in the air is over the others. On the ground at either end of a jump it stays
        // where it is, and they make room.
        let jumping = [i, j].map(|n| self.units[n].jump);
        if jumping.iter().flatten().any(Jump::in_air) {
            return;
        }
        // A worker walking to its place at a node goes through its own side's workers
        // standing at theirs: no two places overlap, so nothing it could be pushed
        // off by is where it's going, and a row of them can't shut it out.
        if self.units[i].owner == self.units[j].owner
            && matches!((self.units[i].footing, self.units[j].footing), (Footing::Bound, Footing::Placed) | (Footing::Placed, Footing::Bound))
        {
            return;
        }
        let (ri, rj) = (ki.radius as i64, kj.radius as i64);
        let (li, lj) = (ki.layer, kj.layer);
        let (pi, pj) = (self.units[i].pos, self.units[j].pos);
        let reach = ri + rj;
        let d2 = pi.dist2(pj);
        if d2 >= reach * reach {
            return;
        }
        let (mut dx, mut dy) = ((pj.x - pi.x) as i64, (pj.y - pi.y) as i64);
        let mut d = crate::terrain::isqrt(d2 as u64) as i64;
        if d == 0 {
            // Exactly on top of each other: split along the line out from the
            // middle of the map, the one made later going outward. (It was
            // along a compass direction drawn from their numbers: the same
            // way up for a pair on one side of a map and for its twins on
            // the other, which on a map that's its own image isn't the same
            // thing.) In the very middle, where there's no way out, it's by
            // their numbers still.
            let middle = Pos::new(self.map.width() as i32 * TILE / 2, self.map.height() as i32 * TILE / 2);
            let out = if self.units[i].id < self.units[j].id { 1 } else { -1 };
            (dx, dy) = ((pi.x - middle.x) as i64 * out, (pi.y - middle.y) as i64 * out);
            d = crate::terrain::isqrt((dx * dx + dy * dy) as u64) as i64;
            if d == 0 {
                let (ex, ey, _) = NEIGHBOURS[((self.units[i].id * 31 + self.units[j].id * 17) % 8) as usize];
                (dx, dy, d) = (ex as i64 * 100, ey as i64 * 100, if ex != 0 && ey != 0 { 141 } else { 100 });
            }
        }
        let overlap = reach - d.min(reach);
        // A stopped unit gives way less than a moving one. One standing still to strike or
        // cast counts as stopped, though its order waits.
        let (mi, mj) = (self.units[i].order.is_some() && !self.units[i].rooted, self.units[j].order.is_some() && !self.units[j].rooted);
        let (share_i, share_j) = match (mi, mj) {
            (true, false) => (3, 1),
            (false, true) => (1, 3),
            _ => (2, 2),
        };
        let push_i = overlap * share_i / 4;
        let push_j = overlap * share_j / 4;
        let ni = short_of_lines(pi, Pos::new(pi.x - (dx * push_i / d) as i32, pi.y - (dy * push_i / d) as i32));
        let nj = short_of_lines(pj, Pos::new(pj.x + (dx * push_j / d) as i32, pj.y + (dy * push_j / d) as i32));
        if jumping[0].is_none() && self.layers[li].can_move(pi, ni) {
            self.units[i].pos = ni;
        }
        if jumping[1].is_none() && self.layers[lj].can_move(pj, nj) {
            self.units[j].pos = nj;
        }
        // Chain arrival.
        for (a, b) in [(i, j), (j, i)] {
            if let (Some(o), None) = (&self.units[a].order, &self.units[b].order)
                && self.units[b].arrived_group == Some(o.group)
                && self.units[a].pos.dist(o.target) < o.arrive * 2
            {
                arrivals.push(a);
            }
        }
    }

    /// A fingerprint of every unit's position and orders, for checking that two
    /// runs went exactly the same way.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |v: u64| {
            for b in v.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100_0000_01b3);
            }
        };
        eat(self.tick);
        for u in &self.units {
            eat(u.id as u64);
            eat(u.kind as u64);
            eat(u.pos.x as u32 as u64);
            eat(u.pos.y as u32 as u64);
            eat(u.order.is_some() as u64);
            if let Some(j) = &u.jump {
                eat(j.ticks as u64);
            }
        }
        h
    }
}
