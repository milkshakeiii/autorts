//! The tactical layer: runs a side's units. It works from the units' numbers alone
//! (ranges, damage, abilities by kind), never their names, so it runs any faction.
//!
//! Once a second it decides the big things: gather the army or attack, where to,
//! whether to fall back, who defends, and whether workers fight or flee. Four times
//! a second it handles the small ones: who shoots what, who steps back, and which
//! abilities to use.
//!
//! It decides the big things by trying the fight out first, on what this side knows (see
//! `fight`):
//! - It attacks on knowing it's ahead: when the fight at the enemy's nearest base, against
//!   everything the enemy is reckoned to have and what shoots there, comes out decisively.
//!   Unseen, the enemy is reckoned to have made as much army as this side.
//! - It carries on while the fight's still worth it, and breaks off when it isn't, unless
//!   running would cost more than staying: that's tried too.
//! - Attacked, it meets the attack if that goes well and falls back if it doesn't.
//! - While it waits, it tries the enemy's whole army coming at it. If it would lose in the open
//!   it waits at home, among its buildings that shoot; if it would lose there too, it asks the
//!   build layer for more of them.
//!
//! It keeps scouts out all match, and what follows from knowing more goes with that: the enemy's
//! workers count as defenders while it has next to no army; with more bases than the enemy is
//! seen to have, a trade that's a little the better will do; an attack called off can be tried
//! again after a minute and a half; and units that are boxed in at home are left out of the
//! reckoning.

use std::collections::{BTreeMap, BTreeSet};

use autorts_sim::combat::{AbilityInfo, AbilityRules, CastTarget, Fighter, Order, Raised, Target};
use autorts_sim::data::{AttackType, BuffOn, Resource, Targets};
use autorts_sim::game::{Game, Task};
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{Layer, NEIGHBOURS, Pos, TILE, flow_field, step_ok};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::build::{far_way, tile_facing};
use crate::fight::{Answer, Prediction, Side, SimBuilding, SimUnit, Trial};
use crate::intel::{Intel, Seen};
use crate::planner::worth;

// Each part of it in a file of its own: what the army does (`field`), the raids and the scouts;
// what they all go by: who does what (`jobs`), the threats at home one by one (`parties`), and
// ways across the map that keep clear of the enemy (`route`); and what a caster's mana goes on
// (`casting`).
mod attack;
mod casting;
mod eyes;
mod field;
mod finish;
mod jobs;
mod lots;
mod parties;
mod post;
mod raids;
mod reach;
mod route;
mod shapes;
#[cfg(test)]
mod trial;

pub use field::Ends;

use casting::Hurt;
use jobs::Job;

const T: i64 = TILE as i64;
/// How often the small decisions are made, in ticks.
pub(crate) const MICRO_EVERY: u64 = 6;
/// How well a fight at home has to come out for the army to count as enough: the enemy has to
/// lose at least this much for every 100 this side does.
const HOLD: u32 = 100;
/// Of what an enemy that's all in could have besides what's known of its army, the
/// share in a hundred it's taken to have (`Tactics::all_in`). Of any other's it's an eighth or a
/// sixteenth (a half or a quarter for a while after that's been too low: `FOUND_LOW_FOR`): most
/// of that went on workers and bases.
///
/// That's for whether its base is safe. Whether its army goes out is by `enemy_worth`, all in or
/// not: with this share there too it won exactly as much against bot rush (0.0 points, 1.7
/// either way, 56 pairs) and was kept home twice as long, 8% of the time and not 4 (2026-12-23).
const ALL_IN_SHARE: u64 = 60;
/// An enemy that's all in sends its fighters as it makes them. While they're being killed, so till
/// this many seconds after it last lost as much as its places make in `ON_ITS_WAY` seconds, there
/// are no more of them out of sight than that. Once it's sent none for longer it may be gathering.
///
/// (What it could have made is reckoned too high, and that only piles up: at 6:00 bot rush had
/// 120 and was reckoned at 610, and v5 made hardly any workers behind several times its army. It
/// called itself exposed for 62 s a match with an army that would have held, now 40, and for a
/// minute on end in 19 matches of a hundred, now 9. It won as much: 0.9 points fewer, 1.1 either
/// way, 111 pairs. With any one kill enough, a trial bot that sent a scout now and then and kept
/// its army home had v5 think itself safe for 29 s before 5:00 when it wasn't, for 18 like this.
/// 2026-12-24.)
const SENDING_FOR: u64 = 60;
const ON_ITS_WAY: u64 = 20;
/// An enemy's all in once its places could have made this much more than this side's, in
/// resources' worth: half a common fighter. (Bot rush is found out by 1:45 in 55 matches of 56.
/// Bots v4 and v5 were taken for it in one of twenty by then and in one of four at 2:30, till
/// their second base had been seen: by 3:30 in one of ten and one of twenty-five. Twice the lead
/// was no better against either: 2026-12-23.)
const ALL_IN_LEAD: u64 = 30;
/// An enemy that's seen to have a tenth more than it was reckoned at, unseen part and all, was
/// reckoned too low: for this many seconds four times as much is taken for granted
/// (`Tactics::safety`). But not for the first few fighters, worth `FEW` or less.
///
/// (A small team of cheap units that all come out of the hall, mostly unseen, was reckoned at 730
/// when it had 1,070. With that team it went from 13 won of 48 against v4 to 22, and from 23 of
/// 108 to 51 before. With other teams and with drafted decks it's the same with it as without:
/// 49.4 +-2.0% of 168 matches, 2026-12-24.)
const FOUND_LOW_FOR: u64 = 150;
const FEW: u32 = 300;
/// This side's army has to have been enough against one for so long before it counts as
/// enough, in seconds. (Without that it won 7 fewer matches in a hundred, two and a half
/// either way: bases and better buildings were begun between two waves.)
const HELD_FOR: u64 = 24;
/// How many seconds ahead the enemy's army is reckoned, when asking whether this side's is enough
/// to hold its base (`Tactics::safety`): a third of this, but for a while after it's been found to
/// be bigger than it was thought.
const AHEAD: u64 = 30;

/// Grid cell for finding nearby enemies, in tiles.
const CELL: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The army gathers at the rally point and defends.
    Gather,
    /// The army is out to destroy enemy buildings.
    Attack,
    /// The army falls back to the rally point until this tick.
    Retreat(u64),
}

/// The forms a kind switches to and back from freely (a Siege Tank and its sieged
/// form, a Lurker and its burrowed one).
pub fn forms(g: &Game, kind: usize) -> Vec<usize> {
    let into = |k: usize| -> Vec<usize> {
        g.combat_kinds[k]
            .abilities
            .iter()
            .filter_map(|a| match &a.rules {
                AbilityRules::Transform { into } => Some(into.clone()),
                _ => None,
            })
            .flatten()
            .collect()
    };
    into(kind).into_iter().filter(|&f| into(f).contains(&kind)).collect()
}

/// What a unit is by what's made: for a form that isn't trained itself, the one that is and
/// switches to it freely, by way of others or not. (A Siege Tank, sieged or not, is a tank.)
pub fn trained_as(g: &Game, kind: usize) -> usize {
    let trained = |k: usize| g.building_kinds.iter().any(|b| b.trains.contains(&k));
    let mut all = vec![kind];
    let mut n = 0;
    while n < all.len() {
        if trained(all[n]) {
            return all[n];
        }
        for f in forms(g, all[n]) {
            if !all.contains(&f) {
                all.push(f);
            }
        }
        n += 1;
    }
    kind
}

/// Mending: a unit that mends fast leaves the fight below this
/// percent of its health,
const MEND_BELOW: i64 = 15;
/// comes back at this percent,
const MEND_UNTIL: i64 = 35;
/// and only leaves at all with this many friends still fighting beside it.
const MEND_COVER: usize = 2;

fn type_index(t: AttackType) -> usize {
    match t {
        AttackType::Melee => 0,
        AttackType::Ranged => 1,
        AttackType::Special => 2,
    }
}

/// What a kind is to the tactical layer, worked out once from its numbers.
#[derive(Clone, Debug, Default)]
struct KindInfo {
    worker: bool,
    /// Has an attack (or a form with one).
    fighter: bool,
    /// No attack, but spells or healing.
    support: bool,
    detects: bool,
    mobile: bool,
    /// Longest attack range, in sub-pixels (0 with no attack).
    range: i64,
    /// The form to switch to that can't move but fights (to deploy), if any.
    deploys_to: Option<usize>,
    /// For a form that can't move: the form that can.
    packs_to: Option<usize>,
    /// The forms it switches to and back from, if it fights.
    forms: Vec<usize>,
    /// What it was made as (`trained_as`).
    made_as: usize,
    /// What it does in a second with its best attack, in thousandths of a point of health.
    dps: i64,
    /// How far round its target its best attack hits.
    blast: i64,
    /// What a point of its health is worth, in thousandths of a resource.
    dense: i64,
    /// What it's worth, in resources.
    worth: u32,
}

/// The side of a square of the map as scouts keep it, in tiles.
const LOOK: i32 = 6;

/// The scouts' squares: the map cut into squares `LOOK` tiles a side, each with when it was last
/// in sight.
///
/// They're laid out from the middle of the map, a line between two squares running through it
/// each way. So a map that's its own image, mirrored or turned half way round, has the same
/// squares at both ends; and what's done with a square (where its middle is, whether that's in
/// sight, which squares are about a point) is done the same way round from either end. (Counted
/// from the map's north-west corner, the two ends of a map that isn't a whole number of squares
/// across fall in the squares differently: Two fronts is 128 tiles wide, and its west base lay in
/// four columns of squares where its east base lay in five. The scout with more squares to look
/// at saw more, and its side, knowing of more, held back from making workers for longer.)
#[derive(Clone, Copy)]
pub(crate) struct Squares {
    /// The map's size, in sub-pixels.
    size: (i32, i32),
    /// How far north and west of the map's corner the squares' corner lies.
    shift: (i32, i32),
}

impl Squares {
    pub(crate) fn of(g: &Game) -> Squares {
        let size = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
        let q = LOOK * TILE;
        let shift = ((q - size.0 / 2 % q) % q, (q - size.1 / 2 % q) % q);
        Squares { size, shift }
    }

    /// How many squares there are, across and down.
    pub(crate) fn count(&self) -> (i32, i32) {
        let q = LOOK * TILE;
        ((self.size.0 - 1 + self.shift.0) / q + 1, (self.size.1 - 1 + self.shift.1) / q + 1)
    }

    /// The square a point is in.
    pub(crate) fn of_point(&self, p: Pos) -> (i32, i32) {
        let q = LOOK * TILE;
        ((p.x.clamp(0, self.size.0 - 1) + self.shift.0) / q, (p.y.clamp(0, self.size.1 - 1) + self.shift.1) / q)
    }

    /// The squares a point is in: more than one for a point on the line between them.
    pub(crate) fn at(&self, p: Pos) -> Vec<(i32, i32)> {
        let (a, b) = (self.of_point(Pos::new(p.x - 1, p.y - 1)), self.of_point(p));
        (a.1..=b.1).flat_map(|y| (a.0..=b.0).map(move |x| (x, y))).collect()
    }

    /// The middle of a square, or of as much of it as is on the map.
    pub(crate) fn middle(&self, c: (i32, i32)) -> Pos {
        let q = LOOK * TILE;
        let mid = |c: i32, shift: i32, size: i32| ((c * q - shift).max(0) + ((c + 1) * q - shift).min(size)) / 2;
        Pos::new(mid(c.0, self.shift.0, self.size.0), mid(c.1, self.shift.1, self.size.1))
    }

    /// The tiles at a square's middle: those it lies between, four of them where the whole square
    /// is on the map.
    pub(crate) fn middle_tiles(&self, c: (i32, i32)) -> Vec<(i32, i32)> {
        let m = self.middle(c);
        let (x1, y1) = m.tile();
        let (x0, y0) = Pos::new(m.x - 1, m.y - 1).tile();
        (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))).collect()
    }

    /// Whether a square's middle is in a player's sight: every tile at it.
    pub(crate) fn in_sight(&self, g: &Game, player: u8, c: (i32, i32)) -> bool {
        self.middle_tiles(c).into_iter().all(|(x, y)| g.visible(player, x, y))
    }

    /// The squares within so many tiles of a point, north, south, east or west.
    pub(crate) fn about(&self, at: Pos, tiles: i32) -> Vec<(i32, i32)> {
        let r = tiles * TILE;
        let (lo, hi) = (self.of_point(Pos::new(at.x - r, at.y - r)), self.of_point(Pos::new((at.x + r).min(self.size.0) - 1, (at.y + r).min(self.size.1) - 1)));
        (lo.1..=hi.1).flat_map(|y| (lo.0..=hi.0).map(move |x| (x, y))).collect()
    }
}
/// After a scouting worker is given work again by an order, how long before
/// another worker is sent to scout, in seconds.
const RECALLED: u64 = 90;

/// The fights a side asks about ahead of time (`Tactics::ask`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Q {
    /// Would the army hold its base? (`Tactics::safety`)
    Safety,
    /// Meet what's coming, or stand at home? And what running from it would cost.
    Defend,
    DefendRun,
    /// Would an attack go well: against the enemy's army at its base, and with
    /// its workers called out as well?
    Attack,
    AttackWorkers,
    /// Not attacking: would the army lose out in front? And at home, too?
    Outmatched,
    AtHome,
    /// With no army at all: has the enemy one that would take the base?
    NoArmy,
    /// Is the fight the attack is in worth carrying on? And what running would cost.
    CarryOn,
    CarryOnRun,
    /// On the way to attack: is it still worth going?
    OnTheWay,
    /// Would the workers near an attack see it off, with whoever's there?
    Workers,
}

/// The two sides of a fight to try: this side's, then the enemy's.
type Sides = (Side, Side);

/// One side of a fight to try, to be gathered in rows (`Tactics::facing`): its units, by kind and
/// health, the middle of where they stand, and its buildings there.
type Gathered<'a> = (&'a [(usize, i64)], Pos, Vec<SimBuilding>);

/// What an attack would be tried with (`Tactics::attack_plan`).
struct AttackPlan {
    /// The base to go for.
    centre: Pos,
    /// The army as it would stand there, against the enemy's army as it's
    /// reckoned and what shoots at the base. `None` with nothing known there
    /// to fight.
    first: Option<Sides>,
    /// The same with the enemy's workers called out: tried when they would
    /// be, if the first comes out well (or there's no first).
    with_workers: Option<Sides>,
}

/// A question that didn't need a fight tried to answer (or couldn't have
/// one), or whose fight has been asked about.
#[derive(Clone, Copy, Debug)]
enum Asked {
    /// Nothing known to try it against.
    Nothing,
    Known(bool),
    Fight,
}

/// What was asked a second ago about attacking, for the decision now.
#[derive(Clone)]
struct AttackAsked {
    /// The base to go for, and whether the two fights were asked about
    /// (`AttackPlan`). `None`: no base to go for.
    plan: Option<(Pos, bool, bool)>,
    outmatched: Asked,
}

/// Where a unit that's ordered to `to` is sent: `to` itself where it can stand
/// there, and otherwise the middle of the nearest tile it can stand on. Of
/// several as near, it's the one nearest this side's home, and then the one
/// nearest the middle of the map.
///
/// The game does as much with an order onto a tile that's blocked, but it looks
/// east of the tile first. An order to the middle of a building, which is where
/// every attack on one is aimed, then ends on the building's east side from
/// both ends of a map: at one base that's in among the workers and their
/// patches, and at the other it's behind the building, away from them.
pub(crate) fn footing(g: &Game, layer: usize, to: Pos, home: Pos) -> Pos {
    let l = &g.world.layers[layer];
    let (tx, ty) = to.tile();
    // A place exactly on the line between two tiles is in both, as the game
    // has it (`Layer::open_near`): a unit can stand there if it can stand on
    // either. (Its tile alone is the eastern or southern of the two, and the
    // twin of that isn't its twin's tile: an army sent to such a place went
    // to it from one end of Causeways and to the nearest tile's middle from
    // the other.)
    let (on_x, on_y) = (to.x % TILE == 0, to.y % TILE == 0);
    if (ty - on_y as i32..=ty).any(|y| (tx - on_x as i32..=tx).any(|x| l.open(x, y))) {
        return to;
    }
    footing_but(g, layer, to, home, &[]).unwrap_or(to)
}

/// The open tile nearest a place, chosen as `footing` has it, but for the tiles in `not`.
fn footing_but(g: &Game, layer: usize, to: Pos, home: Pos, not: &[(i32, i32)]) -> Option<Pos> {
    let l = &g.world.layers[layer];
    let (tx, ty) = to.tile();
    let (w, h) = (g.world.map.width() as i32, g.world.map.height() as i32);
    let middle = Pos::new(w * TILE / 2, h * TILE / 2);
    // A wider look each time. A tile outside the box is more than `r` tiles
    // from `to`, so the nearest inside that's within `r` is the nearest of all.
    let mut r = 3;
    while r < 2 * w.max(h) {
        let near = (ty - r..=ty + r)
            .flat_map(|y| (tx - r..=tx + r).map(move |x| (x, y)))
            .filter(|&(x, y)| l.open(x, y) && !not.contains(&(x, y)))
            .map(|(x, y)| (Pos::tile_center(x, y), x, y))
            .filter(|(p, _, _)| p.dist(to) <= r as i64 * T)
            .min_by_key(|&(p, x, y)| (p.dist(to), p.dist(home), p.dist(middle), y, x));
        if let Some((p, _, _)) = near {
            return Some(p);
        }
        r *= 2;
    }
    None
}

/// Where units with no attack stand: the middle of the tile two tiles behind
/// the army, on the side away from where it's headed (the army's own tile,
/// once it's within three tiles of there).
///
/// Two tiles straight back from the middle of a main building four tiles wide
/// is exactly on the line between two tiles. Its tile was taken rounding
/// down, so the healers stood a tile farther back at one end of a map than at
/// the other. Now it's the tile as this side reads the map (`Intel::tile_of`).
pub(crate) fn behind(intel: &Intel, with_army: Pos, headed: Pos) -> Pos {
    let d = with_army.dist(headed).max(1);
    let back = if d > 3 * T { 2 * T } else { 0 };
    let spot = Pos::new(with_army.x - ((headed.x - with_army.x) as i64 * back / d) as i32, with_army.y - ((headed.y - with_army.y) as i64 * back / d) as i32);
    let (tx, ty) = intel.tile_of(spot);
    Pos::tile_center(tx, ty)
}

/// Whether a place is inside a block of tiles (`(x, y, w, h)`, a building's).
/// A place exactly on its edge is inside it, whichever edge. (With only its west
/// and north ones counted, the middle of a group of towers can be on one, and
/// then an army told to wait there stood out in front of the building from one
/// end of a map, and on its wall from the other.)
pub(crate) fn in_or_on(to: Pos, (x, y, w, h): (i32, i32, i32, i32)) -> bool {
    let (x0, y0) = (x * TILE, y * TILE);
    to.x >= x0 && to.y >= y0 && to.x <= x0 + w * TILE && to.y <= y0 + h * TILE
}

/// The most tiles a pocket has: open ground that's shut in on every side.
const POCKET: usize = 150;

/// The pocket a tile is in, or nothing if there's more ground than that round it.
fn pocket(l: &Layer, at: (i32, i32)) -> Vec<(i32, i32)> {
    let mut found = vec![at];
    let mut next = 0;
    while next < found.len() {
        let (x, y) = found[next];
        next += 1;
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
            let to = (x + dx, y + dy);
            if step_ok(l, x, y, dx, dy) && !found.contains(&to) {
                found.push(to);
            }
        }
        // (A climber gets out over a cliff.)
        for hop in l.hops_from(x, y) {
            if !found.contains(&hop.to) {
                found.push(hop.to);
            }
        }
        if found.len() > POCKET {
            return Vec::new();
        }
    }
    found
}

/// Where units sent to a place are ordered to, for each way of walking.
///
/// That's the place's `footing`, but not one that's in a pocket, unless the unit's in there too:
/// the game drops an order to a place that can't be walked to. (On the middle of an enemy's
/// buildings there were three tiles open to big units, with no way in to them. An army at the
/// supply limit was sent there four times in two minutes, and stood at its own front door with
/// 2,000 in the bank, 2026-12-23.)
#[derive(Default)]
struct Feet(Vec<(usize, Pos, Vec<(i32, i32)>, Pos)>);

impl Feet {
    fn of(&mut self, g: &Game, home: Pos, id: u32, to: Pos) -> Pos {
        let Some(u) = g.world.unit(id).filter(|u| !g.world.kinds[u.kind].flies()) else { return to };
        let layer = g.world.kinds[u.kind].layer;
        let i = self.0.iter().position(|f| f.0 == layer).unwrap_or_else(|| {
            let near = footing(g, layer, to, home);
            let (shut, out) = Feet::out_of_pockets(g, layer, to, near, home);
            self.0.push((layer, near, shut, out));
            self.0.len() - 1
        });
        let (_, near, shut, out) = &self.0[i];
        if shut.contains(&u.pos.tile()) { *near } else { *out }
    }

    /// The pocket that `near` is in, and the nearest open place to `to` that's in none.
    fn out_of_pockets(g: &Game, layer: usize, to: Pos, near: Pos, home: Pos) -> (Vec<(i32, i32)>, Pos) {
        let l = &g.world.layers[layer];
        // (A place on the line between two tiles is in both, as `footing` has it. By its own tile
        // alone an army on Causeways was sent round a pocket at one end, and into it at the
        // other: 2026-12-23.)
        let (tx, ty) = near.tile();
        let (on_x, on_y) = (near.x % TILE == 0, near.y % TILE == 0);
        let mut shut: Vec<(i32, i32)> = Vec::new();
        for at in (ty - on_y as i32..=ty).flat_map(|y| (tx - on_x as i32..=tx).map(move |x| (x, y))) {
            if l.open(at.0, at.1) && !shut.contains(&at) {
                shut.extend(pocket(l, at));
            }
        }
        let mut all = shut.clone();
        let mut out = near;
        while !all.is_empty() {
            let Some(p) = footing_but(g, layer, to, home, &all) else { return (shut, near) };
            out = p;
            let more = pocket(l, p.tile());
            if more.is_empty() {
                break;
            }
            all.extend(more);
        }
        (shut, out)
    }
}

/// Orders the units of the side whose home is at `home` to move to a place, or to attack their
/// way there: each to its footing there (see `Feet`).
fn order_to(g: &mut Game, home: Pos, ids: &[u32], to: Pos, attack: bool) {
    let mut groups: Vec<(Pos, Vec<u32>)> = Vec::new();
    let mut feet = Feet::default();
    for &id in ids {
        let at = feet.of(g, home, id, to);
        match groups.iter_mut().find(|(p, _)| *p == at) {
            Some((_, v)) => v.push(id),
            None => groups.push((at, vec![id])),
        }
    }
    for (at, ids) in groups {
        if attack {
            g.order_attack_move(&ids, at);
        } else {
            g.order_move_units(&ids, at);
        }
    }
}

#[derive(Clone)]
pub struct Tactics {
    pub me: u8,
    /// Which of the two players' ticks it thinks on: its own, unless the match
    /// drew the other's (see `Bot::think_on`).
    pub turn: u8,
    /// This side's start.
    home: Pos,
    pub mode: Mode,
    /// The strength the army needs before it attacks.
    pub bar: i64,
    /// The units in the main army (while attacking; otherwise every fighter is).
    army: BTreeSet<u32>,
    /// Where the army is headed.
    pub(crate) objective: Pos,
    /// Hurt units keeping out of the fight until they've mended.
    mending: BTreeSet<u32>,
    /// Units stepping back from a fight, and until when.
    pulled: BTreeMap<u32, u64>,
    /// When each unit may step back again.
    pull_rest: BTreeMap<u32, u64>,
    /// Workers called to fight, and workers running away.
    fighting_workers: BTreeSet<u32>,
    fleeing_workers: BTreeSet<u32>,
    /// When each deployed unit last had something to shoot.
    last_busy: BTreeMap<u32, u64>,
    /// Those changing form, till they've had their orders again.
    changing: BTreeSet<u32>,
    /// The walking path from home to the enemy's start, in tiles, and the enemy's to this side's
    /// home as its own bot would measure it (`walk_between`).
    paths: (Path, Path),
    kinds: Vec<KindInfo>,
    /// Units backing away between shots.
    kiting: BTreeSet<u32>,
    /// Whether there's a build layer to tell how big an army is wanted (see
    /// `safety`). A human player's side has none: the player builds.
    pub advises: bool,
    /// Something being tried out is switched on (bot v5x: see `Bot::new`).
    pub alt: bool,
    /// How each of this side's units has been hurt of late.
    hurt: BTreeMap<u32, Hurt>,
    /// The casters it's sent to cast something: what, and at what.
    sent: BTreeMap<u32, (usize, CastTarget)>,
    /// Units that fight hand to hand on their way to an enemy: which, how near they've got, and
    /// since when they've got no nearer. And what each has given up on, and until when.
    stalled: BTreeMap<u32, (u32, i64, u64)>,
    given_up: BTreeMap<u32, (u32, u64)>,
    /// Units out scouting.
    scouts: BTreeSet<u32>,
    /// Scouts this side's AI sent out itself, rather than the player.
    own_scouts: BTreeSet<u32>,
    /// When a scout last got right up to the enemy's start.
    pub(crate) looked_at: Option<u64>,
    /// Scouts that don't fight, on their way home.
    returning: BTreeSet<u32>,
    /// When each of the scouts' squares was last in sight, and the squares
    /// given up on for now (till when).
    seen_at: BTreeMap<(i32, i32), u64>,
    blocked: BTreeMap<(i32, i32), u64>,
    next_scout: u64,
    /// No worker is sent to scout before this: a scouting worker was given
    /// work again by an order (see `RECALLED`).
    workers_wait: u64,
    rng: Rng,
    /// Where the attack is headed: the middle of a group of enemy buildings.
    target: Option<Pos>,
    /// When to think about fights again.
    next_think: u64,
    /// At full supply the army goes whatever the odds, and doesn't turn back.
    committed: bool,
    /// While defending: where to make a stand instead of at the threat, when
    /// meeting it head on would go badly.
    defend_at: Option<Pos>,
    /// How the last fight tried came out, for logs.
    pub last_tried: Option<Prediction>,
    /// Every fighter this side has made, and what they cost in all: the enemy,
    /// unseen, is reckoned to have made as much.
    made: BTreeSet<u32>,
    made_worth: u64,
    /// After an attack that was called off: the strength to have before trying
    /// again, unless the enemy's army is seen to have shrunk from what it was
    /// reckoned at then.
    retry: Option<(i64, u32)>,
    /// When that attack was called off.
    retry_at: u64,
    /// Where each fighter was at the last check (every twenty seconds), and
    /// the ones that were told to go somewhere and haven't moved since: boxed
    /// in, most likely. They're left out of the army's reckoning.
    was_at: BTreeMap<u32, Pos>,
    stuck: BTreeSet<u32>,
    /// Each fighter's health a second ago, and until when the army counts as
    /// under fire from something it can't see.
    health: BTreeMap<u32, i64>,
    shelled_until: u64,
    /// When to think about a fight at home again.
    next_defend: u64,
    /// Until when an army that's closed up on its way to attack won't stop to again: closing up is
    /// only given so long, so a unit that can't come (boxed in at home, say) doesn't hold the army
    /// for good.
    no_closing_until: u64,
    /// How the attack stands, in words, for working on it.
    pub attack_notes: String,
    /// When this side last made a fighter.
    last_made: u64,
    /// Whether the army waits at its bases, with what shoots there, and not out
    /// in front: it does when the enemy's army would beat it in the open.
    pub hold_back: bool,
    /// And whether it would lose even there: then more buildings that shoot
    /// are wanted (the build layer's told).
    pub towers_wanted: bool,
    /// How many scouts never came back (for working on them).
    pub scouts_lost: u32,
    /// How the attacks have gone (for working on them).
    pub ends: field::Ends,
    /// Whether the enemy's faction has anything that makes a fighter. One with
    /// nothing (a campaign's nest and its guards) has made no army since the
    /// start: what's been seen of it is all there is (`enemy_worth`).
    enemy_trains: bool,
    /// What the build layer says it could add to the army in the next twenty
    /// seconds (unit kinds).
    pub potential: Vec<usize>,
    /// What the build layer could make again in three quarters of a minute if
    /// this side's army were lost (unit kinds): with a bank and the places to spend it, an army
    /// at the supply limit is there to be traded away (`made_again`).
    pub remake: Vec<usize>,
    /// For the build layer: whether the enemy's whole army, as it's reckoned,
    /// would come off the better against this side's at home.
    /// While that army's still at its own end of the map, what could be added
    /// in time counts too; once it's on its way (`incoming`), only what's
    /// there.
    pub exposed: bool,
    pub incoming: bool,
    /// For `safety`: whether the enemy's put all it has into fighting now.
    /// No second base of its is known of, and the places it was seen with could have made more
    /// than this side's could. Once that's so it stays so until a second base turns up.
    pub all_in: bool,
    /// What had been killed of the enemy's, in resources' worth, when that had last grown by as
    /// much as its places make in `ON_ITS_WAY` seconds, and when that was (`safety`).
    enemy_lost: (u64, u64),
    /// When this side was last found to be exposed.
    exposed_at: u64,
    /// Till when the enemy's army isn't reckoned low, having been found to be bigger
    /// (`FOUND_LOW_FOR`).
    low_until: u64,
    /// What this side's places could have made in fighters so far, and the enemy's that are
    /// known of (`tally`).
    pub(crate) places_made: (u64, u64),
    /// What the enemy's army was reckoned to be worth, the last time that
    /// was asked.
    pub reckoned: u32,
    next_safety: u64,
    /// What the enemy could have made in fighters so far, in resources' worth,
    /// and how many workers it's taken to have (see `tally`).
    pub(crate) enemy_made: u64,
    pub(crate) enemy_income: u64,
    enemy_income_milli: u64,
    /// How fast the enemy could add to its army, in resources' worth a
    /// second: what its places for making fighters turn out flat out, or
    /// what's coming in, whichever is less.
    pub(crate) enemy_rate: u64,
    pub(crate) enemy_built: u64,
    pub(crate) enemy_spent: u64,
    pub(crate) enemy_workers: usize,
    /// The same reckoned another way: with an economy as big as this side's
    /// (see `tally`).
    enemy_income_like_mine_milli: u64,
    pub(crate) enemy_income_like_mine: u64,
    pub(crate) enemy_spent_like_mine: u64,
    /// Its base hasn't been looked at for long enough that it could have put
    /// up more to make an army with.
    pub(crate) enemy_unwatched: bool,
    /// Whether stepping back when hurt is on (a switch, for tests).
    pub pull_back: bool,
    /// Whether backing away between shots is on (a switch, for tests).
    pub kite: bool,
    /// Whether taking other forms is on (a switch, for tests).
    pub changes: bool,
    /// Whether what's a danger to nobody near it is shot last: where this side has units that
    /// change form and move in both, and so can be where they can't be hit. (Without it a team of
    /// beetles that fly won 38% of 64 matches against the bot as it was, and with it 55% of 320.
    /// Terran, which has no such units, won 35% of 128 with it and 49% of 192 without: its
    /// practice fights had it go for Battlecruisers against tanks, and it was beaten before they
    /// came. Counting how long they take to come didn't mend that. 2026-12-27.)
    by_danger: bool,
    /// Whether choosing targets is on (a switch, for tests).
    pub focus: bool,
    /// The fights asked about and not yet answered for. A fight is asked about a
    /// second before its answer is wanted, so it can be tried meanwhile on a
    /// helper thread (`fight::use_helpers`) and a long one doesn't hold a tick
    /// up. (Henry, 2026-12-12, of the pauses: "If we can fix it with some kind
    /// of amortization or strictly time boxed thinking thread that [would] be
    /// good.") The army's big decisions are made on a fight tried from where
    /// things stood a second before. What's asked and what's answered are the
    /// same with helper threads or without, so a match plays out the same in
    /// the window, in a replay and in the league.
    asked: BTreeMap<Q, Answer>,
    /// What went with the questions: for standing against what's coming,
    /// whether the army had fallen back and whether running was asked about
    /// too; for attacking, see `AttackAsked`; for a fight the attack is in,
    /// whether running was asked about; on the way, the base it's going for.
    defend_asked: Option<(bool, bool)>,
    attack_asked: Option<AttackAsked>,
    carry_asked: Option<bool>,
    way_asked: Option<Pos>,
    /// And how many workers were to join those fighting near them, and where the enemy was
    /// (`workers_tried`).
    workers_asked: (usize, Pos),
    /// Who's scouting, raiding and guarding (the rest are the army's), the
    /// enemy's parties at this side's bases, the careful ways somebody's walking; and what
    /// the army's part of the layer, the raids' and the scouts' each keep to themselves.
    jobs: jobs::Jobs,
    parties: parties::Parties,
    ways: route::Ways,
    field: field::Field,
    raids: raids::Raids,
    lookout: eyes::Lookout,
}

/// A walking path, tile by tile.
type Path = Vec<(i32, i32)>;

/// The walking path from one home to the other, tile by tile: the same from
/// either end of the map, turned round.
///
/// South and east, for where it starts (three tiles south of home) and which of two ways on that
/// are as long as each other it takes, are whichever way the far home lies. (By the compass, the
/// two players' paths weren't each other's image, and on Causeways, where each main's two ways
/// out are exactly as long, one player's army gathered at its front door and the other's at its
/// back.)
pub(crate) fn walk_between(g: &Game, from: Pos, to: Pos) -> Path {
    let walk = &g.world.layers[g.world.walk];
    let (sx, sy) = far_way(from, to);
    let (from, to) = (tile_facing(from, (sx, sy)), tile_facing(to, (sx, sy)));
    let (Some(goal), Some(mut at)) = (walk.nearest_open(to.0, to.1 + 3 * sy), walk.nearest_open(from.0, from.1 + 3 * sy)) else { return Vec::new() };
    let field = flow_field(walk, goal);
    let cost = |(x, y): (i32, i32)| field[(y * walk.w + x) as usize];
    let mut path = vec![at];
    while path.len() <= 4000 {
        let mut best: Option<(u32, (i32, i32))> = None;
        for &(dx, dy, _) in &NEIGHBOURS {
            let (dx, dy) = (dx * sx, dy * sy);
            if !step_ok(walk, at.0, at.1, dx, dy) {
                continue;
            }
            let next = (at.0 + dx, at.1 + dy);
            if cost(next) < cost(at) && best.is_none_or(|(d, _)| cost(next) < d) {
                best = Some((cost(next), next));
            }
        }
        let Some((_, next)) = best else { break };
        at = next;
        path.push(at);
    }
    path
}

/// The strength of some units together.
fn power(g: &Game, intel: &Intel, ids: &[u32]) -> i64 {
    ids.iter().map(|&id| intel.unit_power(g, id)).sum()
}

struct Me {
    id: u32,
    kind: usize,
    pos: Pos,
    hp: i64,
    radius: i64,
}

/// Enemy units in sight, in a grid for finding the ones near a point.
pub(crate) struct Near<'a> {
    seen: &'a [Seen],
    cells: autorts_sim::combat::Cells,
    w: i32,
    h: i32,
}

impl<'a> Near<'a> {
    pub(crate) fn new(g: &Game, seen: &'a [Seen]) -> Near<'a> {
        let w = (g.world.map.width() as i32 + CELL - 1) / CELL;
        let h = (g.world.map.height() as i32 + CELL - 1) / CELL;
        let at = |s: &Seen| Some(((s.pos.y / (CELL * TILE)).clamp(0, h - 1) * w + (s.pos.x / (CELL * TILE)).clamp(0, w - 1)) as usize);
        Near { seen, cells: autorts_sim::combat::Cells::new((w * h) as usize, seen.iter().map(at)), w, h }
    }

    /// The indices of enemies within `r` of a point (centre to centre).
    ///
    /// They come in the order the enemies are listed, which is the order they
    /// were made in. (As the grid is looked through they'd come from its
    /// north-west square: and whoever takes "the best of these" takes the
    /// first of two as good, so of two enemies of a kind with the same health
    /// a unit shot the north-western one, at both ends of a map. Most of what
    /// parted a match from its image after two and a half minutes was this:
    /// maps/README.md, "Found while drawing them", 3r.)
    pub(crate) fn within(&self, p: Pos, r: i64) -> Vec<usize> {
        let c = CELL * TILE;
        let (x0, y0) = (((p.x as i64 - r) / c as i64).clamp(0, self.w as i64 - 1) as i32, ((p.y as i64 - r) / c as i64).clamp(0, self.h as i64 - 1) as i32);
        let (x1, y1) = (((p.x as i64 + r) / c as i64).clamp(0, self.w as i64 - 1) as i32, ((p.y as i64 + r) / c as i64).clamp(0, self.h as i64 - 1) as i32);
        let rows = || (y0..=y1).map(|cy| (cy * self.w + x0) as usize..=(cy * self.w + x1) as usize);
        let mut out = Vec::with_capacity(rows().flatten().map(|cell| self.cells.of(cell).len()).sum());
        for row in rows() {
            for cell in row {
                for &i in self.cells.of(cell) {
                    if self.seen[i as usize].pos.dist2(p) <= r * r {
                        out.push(i as usize);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }
}

impl Tactics {
    pub fn new(g: &Game, intel: &Intel, seed: u64) -> Tactics {
        let mut rng = Rng::new(seed ^ 0x7ac7);
        let kinds: Vec<KindInfo> = (0..g.units.len())
            .map(|k| {
                let ck = &g.combat_kinds[k];
                let mobile = g.world.kinds[k].mask != 0;
                let fs = forms(g, k);
                let fights = |k: usize| !g.combat_kinds[k].attacks.is_empty();
                let worker = !g.units[k].gather.is_empty();
                let fighter = !worker && (fights(k) || fs.iter().any(|&f| fights(f)));
                KindInfo {
                    worker,
                    fighter,
                    support: !worker && !fighter && ck.abilities.iter().any(|a| a.rules.mana() > 0 || matches!(a.rules, AbilityRules::Heal { .. } | AbilityRules::Buff { .. })),
                    detects: ck.detects(),
                    mobile,
                    range: ck.attacks.iter().map(|a| a.range).max().unwrap_or(0),
                    deploys_to: if mobile { fs.iter().copied().find(|&f| g.world.kinds[f].mask == 0 && fights(f)) } else { None },
                    packs_to: if mobile { None } else { fs.iter().copied().find(|&f| g.world.kinds[f].mask != 0) },
                    forms: if fighter { fs.clone() } else { Vec::new() },
                    made_as: trained_as(g, k),
                    dps: ck.attacks.iter().map(|a| a.damage * TICKS_PER_SECOND as i64 / a.cooldown.max(1) as i64).max().unwrap_or(0),
                    blast: ck.attacks.iter().filter_map(|a| a.area.map(|r| r.1)).max().unwrap_or(0),
                    worth: worth(g, k),
                    dense: worth(g, k) as i64 * 1_000_000 / ck.health.max(1),
                }
            })
            .collect();
        let changes_form = |k: &KindInfo| k.mobile && k.forms.iter().any(|&f| kinds[f].mobile);
        let by_danger = kinds.iter().zip(&g.units).any(|(k, u)| u.faction == g.player(intel.me).faction && changes_form(k));
        // About twenty-five Marines' worth, give or take: without having seen the
        // enemy's army, it's safer to let it come first.
        let bar = 5500 + rng.below(1500) as i64;
        Tactics {
            me: intel.me,
            turn: intel.me,
            home: intel.home,
            mode: Mode::Gather,
            bar,
            army: BTreeSet::new(),
            objective: intel.home,
            mending: BTreeSet::new(),
            pulled: BTreeMap::new(),
            pull_rest: BTreeMap::new(),
            fighting_workers: BTreeSet::new(),
            fleeing_workers: BTreeSet::new(),
            last_busy: BTreeMap::new(),
            changing: BTreeSet::new(),
            paths: (walk_between(g, intel.home, intel.enemy_home), walk_between(g, intel.enemy_home, intel.home)),
            kinds,
            kiting: BTreeSet::new(),
            advises: true,
            alt: false,
            hurt: BTreeMap::new(),
            sent: BTreeMap::new(),
            stalled: BTreeMap::new(),
            given_up: BTreeMap::new(),
            scouts: BTreeSet::new(),
            own_scouts: BTreeSet::new(),
            seen_at: BTreeMap::new(),
            blocked: BTreeMap::new(),
            looked_at: None,
            returning: BTreeSet::new(),
            next_scout: (40 + rng.below(10)) * TICKS_PER_SECOND as u64,
            workers_wait: 0,
            rng,
            target: None,
            next_think: 0,
            committed: false,
            defend_at: None,
            last_tried: None,
            made: BTreeSet::new(),
            made_worth: 0,
            retry: None,
            retry_at: 0,
            was_at: BTreeMap::new(),
            stuck: BTreeSet::new(),
            health: BTreeMap::new(),
            shelled_until: 0,
            next_defend: 0,
            no_closing_until: 0,
            attack_notes: String::new(),
            last_made: 0,
            hold_back: false,
            towers_wanted: false,
            scouts_lost: 0,
            ends: Default::default(),
            enemy_trains: {
                let faction = g.player(intel.enemy).faction;
                (0..g.building_kinds.len()).any(|b| g.building_kinds[b].faction == faction && g.building_kinds[b].trains.iter().any(|&u| crate::intel::fights(g, u)))
            },
            potential: Vec::new(),
            remake: Vec::new(),
            exposed: false,
            incoming: false,
            all_in: false,
            enemy_lost: (0, 0),
            exposed_at: 0,
            low_until: 0,
            places_made: (0, 0),
            reckoned: 0,
            next_safety: 0,
            enemy_made: 0,
            enemy_income: 0,
            enemy_income_milli: 0,
            enemy_rate: 0,
            enemy_built: 0,
            enemy_spent: 0,
            enemy_workers: 0,
            enemy_income_like_mine_milli: 0,
            enemy_income_like_mine: 0,
            enemy_spent_like_mine: 0,
            enemy_unwatched: false,
            pull_back: true,
            kite: true,
            changes: true,
            by_danger,
            focus: true,
            asked: BTreeMap::new(),
            defend_asked: None,
            attack_asked: None,
            carry_asked: None,
            way_asked: None,
            workers_asked: (0, Pos::default()),
            jobs: Default::default(),
            parties: Default::default(),
            ways: Default::default(),
            field: Default::default(),
            raids: Default::default(),
            lookout: Default::default(),
        }
    }

    /// Asks for a fight to be tried, for its answer a second on (`asked`).
    ///
    /// (That's long enough for the biggest, now that none is tried with more than
    /// `fight::AT_MOST`: reckoned on a machine eight times slower than the one it was measured
    /// on, with four helpers, 34 matches of up to 620 units waited four times in 430 minutes,
    /// a ninth of a second at most, where they'd waited 1234 times, for up to two seconds. With
    /// two seconds for those of over sixty units they waited twice, and the bot scored 46.6
    /// +-2.0% against itself without all this, 112 pairs. 2026-12-22.)
    fn ask(&mut self, q: Q, g: &Game, sides: &Sides, seconds: u32, flee: bool) {
        self.asked.insert(q, crate::fight::ask(q, Trial::new(g, self.me, &sides.0, &sides.1, seconds, true, flee)));
    }

    /// What it's going by this second, for `trace`: places as this side
    /// reads the map.
    fn says(&self, g: &Game, intel: &Intel) -> String {
        let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
        let read = |p: Pos| intel.frame.as_read(p, w, h);
        format!(
            "player {}'s army: {:?}, the enemy's reckoned {:?}, needs {}, units {:?}, headed {:?} for {:?}, mending {:?}, stepped back {:?}, workers fighting {:?} fleeing {:?}, scouts {:?} {:?} {:?}, committed {}, last tried {:?}, made {} worth {}, retry {:?} {}, stuck {:?}, shelled {}, next {} {} {}, closing {}, holds back {}, towers {}, could add {:?}, exposed {} incoming {} reckoned {}, {}, {}, {}, enemy all in {} by places {:?}, lost {:?}",
            self.me,
            self.mode,
            (self.enemy_workers, self.enemy_income, self.enemy_income_like_mine, self.enemy_made, self.enemy_rate, self.enemy_built, self.enemy_spent, self.enemy_unwatched),
            self.bar,
            self.army,
            read(self.objective),
            self.target.map(read),
            self.mending,
            self.pulled,
            self.fighting_workers,
            self.fleeing_workers,
            self.scouts,
            self.own_scouts,
            (self.looked_at, &self.returning, self.next_scout),
            self.committed,
            self.last_tried,
            self.made.len(),
            self.made_worth,
            self.retry,
            self.retry_at,
            self.stuck,
            self.shelled_until,
            self.next_think,
            self.next_defend,
            self.next_safety,
            self.no_closing_until,
            self.hold_back,
            self.towers_wanted,
            self.potential,
            self.exposed,
            self.incoming,
            self.reckoned,
            self.jobs.says(),
            self.parties.says(read),
            self.raids.says(read),
            self.all_in,
            self.places_made,
            self.enemy_lost
        )
    }

    /// The answer to a fight that was asked about, if it was: waited for, if
    /// it's still being tried.
    fn answer(&mut self, q: Q) -> Option<Prediction> {
        let p = self.asked.remove(&q).map(Answer::take);
        crate::trace::say(|| format!("player {} asked {q:?} and was told {p:?}", self.me));
        p
    }

    /// Fights asked about whose answers aren't wanted any more.
    fn forget(&mut self, qs: &[Q]) {
        for q in qs {
            self.asked.remove(q);
        }
    }

    /// Where the army waits when it's holding back: at the base nearest the
    /// enemy, among the buildings that shoot there if there are any.
    fn home_stand(&self, g: &Game, intel: &Intel) -> Pos {
        let me = self.me;
        let Some(hall) = g.buildings.iter().filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).map(|b| g.building_center(b)).min_by_key(|c| c.dist(intel.enemy_home)) else {
            return intel.home;
        };
        let towers: Vec<Pos> = g.buildings.iter().filter(|b| b.owner == me && b.complete && intel.building_power[b.kind] > 0).map(|b| g.building_center(b)).filter(|c| c.dist(hall) < 12 * T).collect();
        if towers.is_empty() {
            return hall;
        }
        intel.frame.mean(towers.iter().copied()).unwrap_or(hall)
    }

    /// The army: every fighter that isn't scouting, raiding or guarding.
    fn fighters(&self, g: &Game) -> Vec<u32> {
        g.world.units.iter().filter(|u| u.owner == self.me && !u.hidden && self.kinds[u.kind].fighter && self.jobs.of(u.id).is_none()).map(|u| u.id).collect()
    }

    /// Whether a unit is out on a raid, or on its way home from one.
    pub fn raiding(&self, id: u32) -> bool {
        self.raid_of(id).is_some()
    }

    /// Whether a unit's on its way home by itself, hurt: from a raid, or from scouting.
    /// It has a raider's job for as long as that takes, but it's no raid.
    pub fn goes_home_hurt(&self, id: u32) -> bool {
        self.jobs.of(id) == Some(raids::HURT_ONES)
    }

    /// Where a unit is headed when it has nothing nearer to do: the raid's target for a
    /// raider, the enemies it's sent at for a guard, a place of its own for one that isn't with
    /// the army just now (`Field::apart`), and the army's objective for the rest.
    fn goal(&self, id: u32) -> Pos {
        match self.raid_of(id) {
            Some((_, target)) => target,
            None if self.jobs.of(id) == Some(Job::Detect) => self.lookout.detects_at.unwrap_or(self.objective),
            None => self.guards_at(id).or_else(|| self.field.apart.get(&id).copied()).unwrap_or(self.objective),
        }
    }

    /// Whether a hurt unit of this kind is worth taking out of a fight to mend:
    /// it gets two fifths of its health back by itself in half a minute.
    fn mends(g: &Game, kind: usize) -> bool {
        let ck = &g.combat_kinds[kind];
        ck.regen * TICKS_PER_SECOND as i64 * 30 * 5 >= ck.health * 2
    }

    /// The army's unit nearest its middle, to measure from.
    ///
    /// The middle isn't rounded, and of two units as near it the one nearer home
    /// is taken. (A pair's middle is as near one of them as the other, and rounded
    /// down it was nearer the one to the west, or the north: the one in front from
    /// one end of a map and the one behind from the other.)
    pub(crate) fn anchor(&self, g: &Game, ids: &[u32]) -> Option<Pos> {
        let ps: Vec<Pos> = ids.iter().filter_map(|&id| g.world.unit(id)).map(|u| u.pos).collect();
        if ps.is_empty() {
            return None;
        }
        let n = ps.len() as i64;
        let (sx, sy) = (ps.iter().map(|p| p.x as i128).sum::<i128>(), ps.iter().map(|p| p.y as i128).sum::<i128>());
        let off = |p: &Pos| (p.x as i128 * n as i128 - sx).pow(2) + (p.y as i128 * n as i128 - sy).pow(2);
        ps.iter().copied().min_by_key(|p| (off(p), p.dist2(self.home)))
    }

    /// Sends units somewhere, fighting on the way, unless they're already headed
    /// there, already there, or busy with a target.
    fn send(&self, g: &mut Game, ids: &[u32], to: Pos, close: i64) {
        let mut feet = Feet::default();
        let go: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|&id| {
                let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { return false };
                if !self.kinds[u.kind].mobile || f.morph.is_some() || self.pulled.contains_key(&id) || self.is_scout(id) || self.mending.contains(&id) {
                    return false;
                }
                // (Where it's been sent already: its footing.)
                let sent = feet.of(g, self.home, id, to);
                match &f.order {
                    Order::AttackMove(p) if *p == sent => false,
                    Order::Cast { .. } => false,
                    Order::Attack(_) => false,
                    _ => f.target.is_none() && u.pos.dist(to) > close,
                }
            })
            .collect();
        if !go.is_empty() {
            order_to(g, self.home, &go, to, true);
        }
    }

    /// One tick. Call it every tick, after `intel.update` has run this second.
    pub fn act(&mut self, g: &mut Game, intel: &mut Intel) {
        let tick = g.world.tick;
        let phase = self.turn as u64 * 3;
        if (tick + phase).is_multiple_of(TICKS_PER_SECOND as u64) {
            self.decide(g, intel);
        }
        if (tick + phase).is_multiple_of(MICRO_EVERY) {
            intel.look(g);
            self.raid_looks_out(g, intel);
            self.micro(g, intel);
        }
        if let Some(who @ (Job::Raid(_), _)) = self.find_a_way(g, intel) {
            self.raid_walks_on(g, intel, who);
        }
    }

    /// For test fights with no bases: every fighter is the army, attacking toward
    /// `objective`, with only the small decisions made: both sides on the same ticks
    /// (see `fight::Trial::run`).
    pub fn skirmish(&mut self, g: &mut Game, intel: &mut Intel, objective: Pos) {
        let tick = g.world.tick;
        if !tick.is_multiple_of(MICRO_EVERY) {
            return;
        }
        self.mode = Mode::Attack;
        self.objective = objective;
        self.army = self.fighters(g).into_iter().collect();
        self.pulled.retain(|id, until| *until > tick && g.world.unit(*id).is_some());
        intel.look(g);
        intel.buries(g);
        self.micro(g, intel);
    }

    // ---- Once a second: what the fights to try are made of ----

    /// This side's part in a fight around a place: the given units within `r` of
    /// it, as they stand, and its buildings that shoot there.
    fn side_of(&self, g: &Game, intel: &Intel, ids: &[u32], around: Pos, r: i64) -> Side {
        let units = ids
            .iter()
            .filter_map(|&id| Some((g.world.unit(id)?, g.fighter(id)?)))
            .filter(|(u, _)| u.pos.dist(around) < r)
            .map(|(u, f)| SimUnit { kind: u.kind, pos: u.pos, hp: f.hp })
            .collect();
        let buildings = g
            .buildings
            .iter()
            .filter(|b| b.owner == self.me && b.complete && intel.building_power[b.kind] > 0 && g.building_center(b).dist(around) < r)
            .map(|b| SimBuilding { kind: b.kind, x: b.x, y: b.y })
            .collect();
        Side { units, buildings }
    }

    /// The enemy's part in a fight around a place, as far as it's known: fighters
    /// in sight within `r`, ones seen there in the last ten seconds, and the
    /// buildings that shoot.
    fn enemy_near(&self, g: &Game, intel: &Intel, around: Pos, r: i64) -> Side {
        self.enemy_about(g, intel, around, r, r, 10)
    }

    /// The same, with fighters remembered within `far` from the last `seconds`.
    fn enemy_about(&self, g: &Game, intel: &Intel, around: Pos, r: i64, far: i64, seconds: u64) -> Side {
        let tick = g.world.tick;
        let fights = |k: usize| g.units[k].gather.is_empty() && intel.power[k] > 0;
        let mut units: Vec<SimUnit> = intel.seen.iter().filter(|s| fights(s.kind) && s.pos.dist(around) < r).map(|s| SimUnit { kind: s.kind, pos: s.pos, hp: s.hp }).collect();
        for m in intel.roster() {
            if m.placed && m.tick + seconds * TICKS_PER_SECOND as u64 >= tick && m.pos.dist(around) < far && !intel.seen.iter().any(|s| s.id == m.id) {
                units.push(SimUnit { kind: m.kind, pos: m.pos, hp: m.hp });
            }
        }
        let buildings = intel
            .known
            .values()
            .filter(|k| intel.building_power[k.kind] > 0)
            .filter(|k| Pos::new(k.x * TILE + g.building_kinds[k.kind].w * TILE / 2, k.y * TILE + g.building_kinds[k.kind].h * TILE / 2).dist(around) < r)
            .map(|k| SimBuilding { kind: k.kind, x: k.x, y: k.y })
            .collect();
        Side { units, buildings }
    }

    /// The known enemy buildings in groups (each within twelve tiles of its
    /// group's middle): the middle, and the buildings in it that shoot.
    fn enemy_bases(&self, g: &Game, intel: &Intel) -> Vec<(Pos, Vec<SimBuilding>)> {
        let mut groups: Vec<(Vec<Pos>, Vec<SimBuilding>)> = Vec::new();
        let middle = |ps: &[Pos]| intel.frame.mean(ps.iter().copied()).unwrap_or_default();
        for k in intel.known.values() {
            let bk = &g.building_kinds[k.kind];
            let c = Pos::new(k.x * TILE + bk.w * TILE / 2, k.y * TILE + bk.h * TILE / 2);
            let i = match groups.iter().position(|(ps, _)| middle(ps).dist(c) < 12 * T) {
                Some(i) => i,
                None => {
                    groups.push((Vec::new(), Vec::new()));
                    groups.len() - 1
                }
            };
            groups[i].0.push(c);
            if intel.building_power[k.kind] > 0 {
                groups[i].1.push(SimBuilding { kind: k.kind, x: k.x, y: k.y });
            }
        }
        groups.into_iter().map(|(ps, towers)| (middle(&ps), towers)).collect()
    }

    /// What the enemy's army is reckoned to be worth: what's known of it (every
    /// fighter remembered, by its health), and the estimate to plan against.
    /// Just after a scout's had a good look, that's what's known. Otherwise
    /// there may be more that hasn't been seen: the enemy is taken to have made
    /// as much army as this side has, less what it's been seen to lose, and the
    /// estimate is a quarter of the way from what's known to that, if that's more.
    ///
    /// (A quarter is nearer the truth than half: with half, a gathered
    /// army that really was half as big again as the enemy's took it to be over 1.3 times what
    /// it was 62% of the time, with a quarter 22%, and one that was really the smaller took it
    /// for 0.68 and 0.64 of what it was. So a strong army that had lost sight of the enemy stood
    /// at home for fear of one that wasn't there: 56 matches, 2026-12-23. Nothing else that a
    /// side knows of told a hidden army from a beaten one any better: what it had killed, the
    /// enemy's money and its places to make an army, how lately it had been seen.)
    fn enemy_worth(&self, g: &Game, intel: &Intel, looked: bool) -> (u32, u32) {
        let known: u64 = intel.roster().map(|r| worth(g, r.kind) as u64 * r.hp.clamp(0, g.max_hp(r.kind)) as u64 / g.max_hp(r.kind).max(1) as u64).sum();
        let mirror = self.made_worth.saturating_sub(intel.killed_worth);
        // (An enemy with nothing that makes a fighter hasn't made as much army
        // as this side, or any: Henry, 2026-12-19, of five of his fighters
        // waiting at home for ten minutes across the map from a nest's eight
        // guards, "it can easily win and yet is doing nothing".)
        let est = if looked || !self.enemy_trains { known } else { known.max((known * 3 + mirror) / 4) };
        (known as u32, est as u32)
    }

    /// Every few seconds: adds up what the enemy could have made in fighters,
    /// two ways.
    ///
    /// By its places for making them (`enemy_made`): those it's been seen to
    /// have, working flat out since they were finished.
    ///
    /// By its money (`enemy_income`): what it's reckoned to have gathered,
    /// going by this side's own income and how many workers the enemy's been
    /// seen with. What its workers and its buildings cost isn't army.
    ///
    /// A scout sees part of a base, and a base goes on growing after it's
    /// left. So the money is reckoned a second way too, as if the enemy had
    /// as many workers as this side (and as many places to work), paid for
    /// like this side's: whichever leaves more for an army stands. And once
    /// its base hasn't been looked at for as long as a place to make an army
    /// takes to put up, the places it was seen with are no limit: it's
    /// taken to have as many as its money can keep busy.
    pub(crate) fn tally(&mut self, g: &Game, intel: &Intel, looked: bool, seconds: u64) {
        let sec = TICKS_PER_SECOND as u64;
        let faction = g.player(intel.enemy).faction;
        let seen = intel.enemy_workers().count();
        let start: usize = (0..g.units.len()).filter(|&u| g.units[u].faction == faction && !g.units[u].gather.is_empty()).map(|u| g.units[u].start_count as usize).sum();
        // (A look at its base is believed; without one, the most seen stands.
        // Before any look at all, it's taken to have as many as this side.)
        let mine = g.world.units.iter().filter(|u| u.owner == self.me && self.kinds[u.kind].worker).count().max(1);
        self.enemy_workers = if self.looked_at.is_none() {
            mine
        } else if looked {
            seen.max(start)
        } else {
            self.enemy_workers.max(seen)
        };
        // What that many workers bring in, at the bases it's known to have
        // (its first, until one's been seen): by how its workers gather, and
        // how many nodes of matter those bases have. (Energy comes in beside
        // matter as it does for this side.)
        // (A building's or a patch's middle is its true middle. By the middle
        // of its middle tile, which for one an even number of tiles across is
        // its eastern or southern one, a patch just ten tiles from a base was
        // counted from one end of a map and not from the other, and the two
        // bots reckoned each other's incomes, and so each other's armies,
        // differently.)
        let middle = |x: i32, y: i32, w: i32, h: i32| Pos::new(x * TILE + w * TILE / 2, y * TILE + h * TILE / 2);
        let mut bases: Vec<Pos> = intel.known.values().filter(|k| k.ready_at <= g.world.tick && !g.building_kinds[k.kind].dropoff.is_empty()).map(|k| middle(k.x, k.y, g.building_kinds[k.kind].w, g.building_kinds[k.kind].h)).collect();
        if bases.is_empty() {
            bases.push(intel.enemy_home);
        }
        let nodes = g
            .nodes
            .iter()
            .filter(|n| n.resource == Resource::Matter)
            .filter(|n| {
                let (x, y, w, h) = n.rect;
                let c = middle(x, y, w, h);
                bases.iter().any(|b| b.dist(c) < 10 * T)
            })
            .count() as u64;
        let matter = (0..g.units.len()).filter(|&u| g.units[u].faction == faction).map(|u| Tactics::brings_in(g, u, self.enemy_workers as u64, nodes)).max().unwrap_or(0);
        crate::trace::say(|| {
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            format!("player {} reckons the enemy's {} workers bring in {matter} from {nodes} patches at bases {:?}", self.me, self.enemy_workers, bases.iter().map(|b| intel.frame.as_read(*b, w, h)).collect::<Vec<_>>())
        });
        let pl = g.player(self.me);
        let income = matter * (pl.gathered_matter_milli + pl.gathered_energy_milli).max(1) / pl.gathered_matter_milli.max(1);
        self.enemy_income_milli += income * seconds;
        self.enemy_income = self.enemy_income_milli / 1000 + (g.rules.starting_resources.matter + g.rules.starting_resources.energy) as u64;
        // The other way: this side's own economy. What it's really gathered,
        // and as many workers as it has.
        let workers_like_mine = self.enemy_workers.max(mine);
        let gathered_before = self.enemy_income_like_mine_milli;
        self.enemy_income_like_mine_milli = pl.gathered_matter_milli + pl.gathered_energy_milli;
        let income_like_mine = (self.enemy_income_like_mine_milli - gathered_before.min(self.enemy_income_like_mine_milli)) / seconds.max(1);
        self.enemy_income_like_mine = self.enemy_income_like_mine_milli / 1000 + (g.rules.starting_resources.matter + g.rules.starting_resources.energy) as u64;
        // (A base never looked at counts as looked at two minutes in, when
        // a first scout would have been and gone.)
        let putting_up = (0..g.building_kinds.len())
            .filter(|&b| g.building_kinds[b].faction == faction && g.building_kinds[b].trains.iter().any(|&u| g.units[u].gather.is_empty() && crate::intel::fights(g, u)))
            .map(|b| g.building_kinds[b].build_ticks as u64)
            .min()
            .unwrap_or(0);
        self.enemy_unwatched = g.world.tick > self.looked_at.unwrap_or(120 * sec) + putting_up + 20 * sec;
        // (Thousandths of matter a tick.)
        let mut places = 0u64;
        for k in intel.known.values().filter(|k| k.ready_at <= g.world.tick) {
            let bk = &g.building_kinds[k.kind];
            let best = bk.trains.iter().filter(|&&u| g.units[u].gather.is_empty() && crate::intel::fights(g, u)).map(|&u| worth(g, u) as u64 * 1000 / g.units[u].build_ticks.max(1) as u64).max().unwrap_or(0);
            places += best * bk.slots as u64;
        }
        // The two sides' places side by side, each counted for what the others there let it
        // make: a Hall that trains every card makes none till there's a den to open them up.
        // (`enemy_made` takes it to turn out the dearest from the start. With that counted
        // this way too the bot won 48 in a hundred against itself without, twice over: it's an
        // enemy reckoned lower everywhere. 2026-12-23.)
        let flat_out = |kinds: Vec<usize>| -> u64 {
            let makes = |u: usize| g.units[u].gather.is_empty() && crate::intel::fights(g, u) && g.units[u].requires.iter().all(|r| kinds.iter().any(|&k| g.building_kinds[k].counts_as.contains(r)));
            let best = |k: usize| g.building_kinds[k].trains.iter().filter(|&&u| makes(u)).map(|&u| worth(g, u) as u64 * 1000 / g.units[u].build_ticks.max(1) as u64).max().unwrap_or(0);
            kinds.iter().map(|&k| best(k) * g.building_kinds[k].slots as u64).sum()
        };
        let own = flat_out(g.buildings.iter().filter(|b| b.owner == self.me && b.complete).map(|b| b.kind).collect());
        let theirs = flat_out(intel.known.values().filter(|k| k.ready_at <= g.world.tick).map(|k| k.kind).collect());
        self.places_made.0 += own * sec / 1000 * seconds;
        self.places_made.1 += theirs * sec / 1000 * seconds;
        let coming_in = income.max(income_like_mine) / 1000;
        let turned_out = if self.enemy_unwatched { (places * sec / 1000).max(coming_in) } else { places * sec / 1000 };
        self.enemy_made += turned_out * seconds;
        self.enemy_rate = turned_out.min(coming_in);
        // What it's spent on other things: the workers beyond those it began
        // with, and the buildings likewise (the most ever known of: one
        // that's gone was paid for all the same).
        let cost = |c: autorts_sim::data::Cost| (c.matter + c.energy) as u64;
        let worker_cost = (0..g.units.len()).filter(|&u| g.units[u].faction == faction && !g.units[u].gather.is_empty()).map(|u| cost(g.units[u].cost)).min().unwrap_or(0);
        let mut counts: BTreeMap<usize, u64> = BTreeMap::new();
        for k in intel.known.values() {
            *counts.entry(k.kind).or_default() += 1;
        }
        let buildings: u64 = counts.iter().map(|(&k, &n)| n.saturating_sub(g.building_kinds[k].start_count as u64) * cost(g.building_kinds[k].cost)).sum();
        self.enemy_built = self.enemy_built.max(buildings);
        self.enemy_spent = self.enemy_built + (self.enemy_workers.saturating_sub(start)) as u64 * worker_cost;
        self.enemy_spent_like_mine = self.enemy_built + (workers_like_mine.saturating_sub(start)) as u64 * worker_cost;
    }

    /// Matter a second, in thousandths, that so many workers of a kind bring
    /// in from so many nodes. One that takes it straight from the node: as
    /// many as the nodes have room for, at the rate it takes it. One that
    /// carries loads back: a load every time at the node and walk there and
    /// back (three and a half tiles each way, as bases are laid out, and a
    /// second and a half for starting, stopping and turning round), but a
    /// node gives no more than a load every time at the node, since one
    /// worker's at it at a time.
    fn brings_in(g: &Game, kind: usize, workers: u64, nodes: u64) -> u64 {
        use autorts_sim::data::Deposit;
        let Some(s) = g.units[kind].gather.iter().find(|s| s.resource == Resource::Matter) else { return 0 };
        let sec = TICKS_PER_SECOND as u64;
        let room = s.max_per_node.max(1) as u64;
        match s.deposit {
            Deposit::Instant => workers.min(nodes * room) * s.rate_milli_per_tick * sec,
            Deposit::CarryBack => {
                let trip = 7 * T as u64 / (g.world.kinds[kind].speed as u64).max(1) + 3 * sec / 2;
                let alone = s.amount_milli * sec / (s.ticks as u64 + trip).max(1);
                (workers * alone).min(nodes * s.amount_milli * sec / (s.ticks as u64).max(1))
            }
        }
    }

    /// The most the enemy's army could be worth, both ways of `tally` allowing, less what's been seen to die.
    pub(crate) fn enemy_could_have(&self, intel: &Intel) -> (u64, u64) {
        let as_seen = self.enemy_income.saturating_sub(self.enemy_spent);
        // (One that's all in has the workers it was seen with, and not as many as this side: with
        // 60 in fighters left to it, it was reckoned at 2,700, for the 34 workers v5 had by then,
        // and v5 went on calling itself exposed. 2026-12-23.)
        let left = if self.all_in { as_seen } else { as_seen.max(self.enemy_income_like_mine.saturating_sub(self.enemy_spent_like_mine)) };
        (self.enemy_made.saturating_sub(intel.killed_worth), left.saturating_sub(intel.killed_worth))
    }

    /// The enemy's whole army as it's reckoned: every fighter remembered (kind
    /// and health), and more of the same kinds to make up the estimate of its
    /// worth. `None` if nothing's known of it.
    fn enemy_force(&self, g: &Game, intel: &Intel, looked: bool) -> Option<Vec<(usize, i64)>> {
        let (known, estimate) = self.enemy_worth(g, intel, looked);
        self.enemy_force_worth(g, intel, known, estimate)
    }

    /// The same, made up to a given worth.
    fn enemy_force_worth(&self, g: &Game, intel: &Intel, known: u32, estimate: u32) -> Option<Vec<(usize, i64)>> {
        let mut units: Vec<(usize, i64)> = intel.roster().map(|r| (r.kind, r.hp)).collect();
        if units.is_empty() {
            // (With none of its army seen but places to make one: the cheapest
            // fighter those places make, as many as it's reckoned to have.)
            let faction = g.player(intel.enemy).faction;
            let seen = |b: usize| intel.buildings_seen.contains(&b) || (g.building_kinds[b].faction == faction && g.building_kinds[b].start_count > 0);
            let k = (0..g.units.len())
                .filter(|&u| g.units[u].faction == faction && g.units[u].gather.is_empty() && crate::intel::fights(g, u))
                .filter(|&u| g.units[u].requires.iter().all(|&r| seen(r)) && (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&u) && seen(b)))
                .min_by_key(|&u| (worth(g, u), u))
                .filter(|_| estimate > 0)?;
            let n = (estimate as u64 / (worth(g, k) as u64).max(1)).min(200);
            if n == 0 {
                return None;
            }
            return Some((0..n).map(|_| (k, g.max_hp(k))).collect());
        }
        if estimate > known {
            let mut by_kind: BTreeMap<usize, u64> = BTreeMap::new();
            for &(k, _) in &units {
                *by_kind.entry(k).or_default() += worth(g, k) as u64;
            }
            let total: u64 = by_kind.values().sum::<u64>().max(1);
            for (k, w) in by_kind {
                let n = ((estimate - known) as u64 * w / total + worth(g, k) as u64 / 2) / (worth(g, k) as u64).max(1);
                units.extend((0..n.min(200)).map(|_| (k, g.max_hp(k))));
            }
        }
        units.sort();
        Some(units)
    }

    /// Units gathered in rows around a place, laid out as seen from there looking
    /// `toward` the other side, so two sides set facing each other are each
    /// other's image. Looking exactly along a row or a column, they're laid out
    /// as `ties` has it: the way this side reads the map (`Frame::signs`).
    pub(crate) fn placed(units: &[(usize, i64)], around: Pos, toward: Pos, ties: (i32, i32)) -> Vec<SimUnit> {
        let way = |to: i32, from: i32, tie: i32| match to.cmp(&from) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal => tie,
        };
        let (sx, sy) = (way(toward.x, around.x, ties.0), way(toward.y, around.y, ties.1));
        units.iter().enumerate().map(|(i, &(kind, hp))| SimUnit { kind, pos: Pos::new(around.x + sx * (i as i32 % 10 - 5) * TILE * 2 / 3, around.y + sy * (i as i32 / 10 - 3) * TILE * 2 / 3), hp }).collect()
    }

    /// Two sides of a fight to try, each gathered in rows and set facing the other: its units, the
    /// middle of where they stand, and its buildings that shoot there. This side's comes first.
    fn facing(intel: &Intel, mine: Gathered, theirs: Gathered) -> Sides {
        let ties = intel.frame.signs();
        let (a, b) = (mine.1, theirs.1);
        (Side { units: Tactics::placed(mine.0, a, b, ties), buildings: mine.2 }, Side { units: Tactics::placed(theirs.0, b, a, ties), buildings: theirs.2 })
    }

    /// Whether the army, where it stands, would lose to the enemy's whole army (as it's
    /// reckoned) coming at it in the open, with no buildings in it: the fight to try (twenty
    /// seconds of it, see `outmatched_by`), or the answer where none is needed. `None` if
    /// there's nothing known to try it against.
    fn outmatched_plan(&self, g: &Game, intel: &Intel, ids: &[u32], from: Pos, looked: bool) -> Option<Result<bool, Sides>> {
        // (Everybody counts, as if they'd gathered: they'd be there by the time it came. By those
        // who happened to stand near its middle, an army half as strong again as the enemy's was
        // held back a twelfth of the time: 2026-12-23.)
        let mine: Vec<(usize, i64)> = self.side_of(g, intel, ids, from, i64::MAX).units.iter().map(|u| (u.kind, u.hp)).collect();
        let units = self.enemy_force(g, intel, looked)?;
        if mine.is_empty() {
            return Some(Ok(true));
        }
        let d = from.dist(intel.enemy_home).max(1);
        let at = Pos::new(from.x + ((intel.enemy_home.x - from.x) as i64 * 12 * T / d) as i32, from.y + ((intel.enemy_home.y - from.y) as i64 * 12 * T / d) as i32);
        Some(Err(Tactics::facing(intel, (&mine, from, Vec::new()), (&units, at, Vec::new()))))
    }

    /// Whether the army counts as outmatched, as that fight came out.
    fn outmatched_by(&self, p: Prediction) -> bool {
        !p.worth_it(if self.hold_back { 120 } else { 90 })
    }

    /// Whether the enemy's whole army (as it's reckoned), coming at the base where the army holds
    /// back, would win there too, against the army and the buildings that shoot there: the fight
    /// to try (twenty-five seconds of it; beaten is when it isn't worth it at 130), or the answer
    /// where none is needed.
    fn at_home_plan(&self, g: &Game, intel: &Intel, ids: &[u32], looked: bool) -> Result<bool, Sides> {
        let Some(units) = self.enemy_force(g, intel, looked) else { return Ok(false) };
        let stand = self.home_stand(g, intel);
        // The army, as if gathered at the stand.
        let mine: Vec<(usize, i64)> = ids.iter().filter_map(|&id| Some((g.world.unit(id)?.kind, g.fighter(id)?.hp))).collect();
        let buildings: Vec<SimBuilding> = g.buildings.iter().filter(|b| b.owner == self.me && b.complete && intel.building_power[b.kind] > 0 && g.building_center(b).dist(stand) < 12 * T).map(|b| SimBuilding { kind: b.kind, x: b.x, y: b.y }).collect();
        let d = stand.dist(intel.enemy_home).max(1);
        let at = Pos::new(stand.x + ((intel.enemy_home.x - stand.x) as i64 * 13 * T / d) as i32, stand.y + ((intel.enemy_home.y - stand.y) as i64 * 13 * T / d) as i32);
        if mine.is_empty() && buildings.is_empty() {
            return Ok(true);
        }
        Err(Tactics::facing(intel, (&mine, stand, buildings), (&units, at, Vec::new())))
    }

    /// Whether this side's exposed, as it was found to be just now. Against an enemy that's all
    /// in it goes on being so until it's held for a while (`HELD_FOR`).
    fn found_exposed(&mut self, tick: u64, exposed: bool) {
        if exposed {
            self.exposed_at = tick;
        }
        self.exposed = exposed || (self.all_in && tick < self.exposed_at + HELD_FOR * TICKS_PER_SECOND as u64);
    }

    /// Whether a fight for the base leaves the enemy standing there with more than twice what
    /// this side has left. (Three fighters who take three with them out of nine are a fair
    /// trade, and so are two fliers nobody can hit: the base is gone all the same.)
    fn overrun(p: &Prediction) -> bool {
        p.theirs.saturating_sub(p.theirs_lost) > p.mine.saturating_sub(p.mine_lost) * 2
    }

    /// For the build layer: is this side's army enough? The
    /// enemy's whole army, as it's reckoned, is tried against it at home: at
    /// the base nearest the enemy, with what shoots there. This side has to
    /// come off at least as well as the enemy (`HOLD`), or it's `exposed`,
    /// and the build layer puts the army before everything else.
    ///
    /// What the build layer could add in the time an attack takes to arrive
    /// counts as there, as long as the enemy's army is still at its own end
    /// of the map: so a side with money coming in and places to spend it
    /// needn't keep its whole army standing about. Once a good part of the
    /// enemy's is seen on this side of the map, only what's there counts.
    fn safety(&mut self, g: &Game, intel: &Intel) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        let me = self.me;
        let looked = self.looked_at.is_some_and(|t| tick < t + 40 * sec);
        self.tally(g, intel, looked, 4);
        let stand = self.home_stand(g, intel);
        let reach = stand.dist(intel.enemy_home) * 11 / 20;
        let (mut all, mut close) = (0u64, 0u64);
        for r in intel.roster() {
            let w = worth(g, r.kind) as u64;
            all += w;
            if r.placed && r.tick + 10 * sec >= tick && (r.pos.dist(stand) < reach || g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(r.pos) < 16 * T)) {
                close += w;
            }
        }
        self.incoming = close > 0 && close * 4 >= all;
        // (Holding its own base is no place for the benefit of the doubt: a
        // look at the enemy's base isn't a look at its army.)
        let (known, _) = self.enemy_worth(g, intel, false);
        // What's known of it, and part of what there could be besides: a
        // sixteenth with scouts on it (half of what's known, by worth, seen in
        // the last three quarters of a minute), and an eighth without. (Four
        // times that made the enemy's army out to be twice what it was, so the
        // bot thought itself exposed half the time, and while it's exposed it
        // makes hardly any workers.)
        let fresh: u64 = intel.roster().filter(|r| r.tick + 45 * sec >= tick).map(|r| worth(g, r.kind) as u64).sum();
        let (by_places, by_money) = self.enemy_could_have(intel);
        let unseen = by_places.min(by_money).saturating_sub(known as u64);
        let part = if fresh * 2 >= known as u64 && known > 0 { 4 } else { 2 };
        // (And four times that all the same for a while once it's been found to have more.)
        if known > FEW && known as u64 * 10 > self.reckoned as u64 * 11 {
            self.low_until = tick + FOUND_LOW_FOR * sec;
        }
        let low = tick >= self.low_until;
        let mut estimate = known + (unseen / if low { part * 4 } else { part }) as u32;
        // (But not of an enemy that's all in. Of the rush's army it knew of less than half, and
        // reckoned it at a third to a half of what it was for as long as it mattered: it put up
        // a second base and better buildings behind three fighters with nine on their way,
        // 2026-12-23.)
        let bases = intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty()).count();
        self.all_in = bases <= 1 && (self.all_in || self.places_made.1.min(by_money) >= self.places_made.0 + ALL_IN_LEAD);
        // (One scout killed says nothing of what's behind it.)
        if intel.killed_worth > self.enemy_lost.0 + self.enemy_rate * ON_ITS_WAY {
            self.enemy_lost = (intel.killed_worth, tick);
        }
        if self.all_in {
            estimate = known + (unseen * ALL_IN_SHARE / 100) as u32;
            if self.enemy_lost.0 > 0 && tick <= self.enemy_lost.1 + SENDING_FOR * sec {
                estimate = estimate.min(known + (self.enemy_rate * ON_ITS_WAY) as u32);
            }
        }
        // (And an army that isn't here yet goes on growing: it's taken as it
        // could be ten seconds on, or half a minute. This side's is counted with what it
        // could add, but adds nothing while the economy comes first, and it
        // takes a while to see that the enemy's has grown and to answer.)
        if !self.incoming {
            estimate += (self.enemy_rate * if low { AHEAD / 3 } else { AHEAD }) as u32;
        }
        self.reckoned = estimate;
        let Some(units) = self.enemy_force_worth(g, intel, known, estimate) else {
            self.found_exposed(tick, false);
            return;
        };
        let mut mine: Vec<(usize, i64)> = g.world.units.iter().filter(|u| u.owner == me && self.kinds[u.kind].fighter).filter_map(|u| Some((u.kind, g.fighter(u.id)?.hp))).collect();
        if !self.incoming {
            mine.extend(self.potential.iter().map(|&k| (k, g.max_hp(k))));
        }
        let buildings: Vec<SimBuilding> =
            g.buildings.iter().filter(|b| b.owner == me && b.complete && (intel.building_power[b.kind] > 0 || g.building_combat[b.kind].detects) && g.building_center(b).dist(stand) < 12 * T).map(|b| SimBuilding { kind: b.kind, x: b.x, y: b.y }).collect();
        if mine.is_empty() && buildings.iter().all(|b| intel.building_power[b.kind] == 0) {
            self.found_exposed(tick, true);
            return;
        }
        let d = stand.dist(intel.enemy_home).max(1);
        let at = Pos::new(stand.x + ((intel.enemy_home.x - stand.x) as i64 * 13 * T / d) as i32, stand.y + ((intel.enemy_home.y - stand.y) as i64 * 13 * T / d) as i32);
        // (`decide` has the answer a second on.)
        self.ask(Q::Safety, g, &Tactics::facing(intel, (&mine, stand, buildings), (&units, at, Vec::new())), 25, false);
    }

    /// An attack called off: no trying again until the army's a quarter
    /// stronger, or the enemy's is seen to be well down.
    fn call_off(&mut self, g: &Game, intel: &Intel, all_power: i64) {
        let (_, estimate) = self.enemy_worth(g, intel, false);
        self.retry = Some((all_power * 5 / 4, estimate));
        self.retry_at = g.world.tick;
    }

    /// What was asked about while gathered, and isn't wanted now.
    fn forget_gathering(&mut self) {
        self.defend_asked = None;
        self.attack_asked = None;
        self.forget(&[Q::Defend, Q::DefendRun, Q::Attack, Q::AttackWorkers, Q::Outmatched, Q::AtHome, Q::NoArmy]);
    }

    /// Whether a fight that's going badly is still better stayed in than run
    /// from, on what running was tried to cost: whatever gets caught.
    fn stay(fight: &Prediction, run: Option<Prediction>) -> bool {
        run.is_some_and(|run| fight.mine_lost as i64 - fight.theirs_lost as i64 <= run.mine_lost as i64)
    }

    /// Turns a unit into a scout: it goes to look at the enemy's base, runs a lap
    /// around the enemy's first building, and comes back, or turns back early if
    /// it gets hurt. Any unit that can move will do. (One the player sent stays
    /// out looking, however hurt it is: it's theirs to spend.)
    pub fn make_scout(&mut self, g: &mut Game, intel: &Intel, id: u32) -> Result<(), &'static str> {
        self.can_scout(g, id)?;
        order_to(g, self.home, &[id], intel.enemy_home, false);
        self.own_scouts.remove(&id);
        self.put_on(g, intel, Job::Scout, &[id]);
        self.scouts.insert(id);
        self.returning.remove(&id);
        self.army.remove(&id);
        self.fighting_workers.remove(&id);
        self.fleeing_workers.remove(&id);
        Ok(())
    }

    /// Whether a unit could be made a scout now, and if not, why not.
    pub fn can_scout(&self, g: &Game, id: u32) -> Result<(), &'static str> {
        let Some(u) = g.world.unit(id) else { return Err("NO SUCH UNIT") };
        if u.owner != self.me {
            return Err("NOT YOURS");
        }
        // (One that this side sent itself can be the player's from now on.)
        if self.scouts.contains(&id) && !self.own_scouts.contains(&id) {
            return Err("ALREADY SCOUTING");
        }
        if !self.kinds[u.kind].mobile || u.hidden || g.fighter(id).is_some_and(|f| f.morph.is_some()) {
            return Err("CAN'T MOVE");
        }
        if matches!(g.tasks.get(&id), Some(Task::Build { .. } | Task::Constructing { .. } | Task::Resume { .. })) {
            return Err("BUSY BUILDING");
        }
        Ok(())
    }

    /// Whether a unit is out scouting, or standing watch.
    pub fn is_scout(&self, id: u32) -> bool {
        matches!(self.jobs.of(id), Some(Job::Scout | Job::Watch))
    }

    /// The units that are out on something of their own: scouting, a raid, guarding.
    pub(crate) fn on_a_job(&self) -> BTreeSet<u32> {
        self.jobs.those(|_| true).into_iter().collect()
    }

    /// How many units are out scouting.
    pub fn scout_count(&self) -> usize {
        self.scouts.len()
    }

    /// What a fighter is to the army, for working on it: a (in the army), s
    /// (a scout), x (given up as stuck), r (the rest).
    pub fn part(&self, id: u32) -> char {
        if self.scouts.contains(&id) {
            's'
        } else if self.stuck.contains(&id) {
            'x'
        } else if self.army.contains(&id) {
            'a'
        } else {
            'r'
        }
    }

    /// Units with no attack. Healers and casters follow the army's middle, and so
    /// does what detects once it's been chosen to (`choose_what_detects`); the rest
    /// stay home.
    fn support(&mut self, g: &mut Game, intel: &Intel, anchor: Pos, rally: Pos) {
        let me = self.me;
        let with_army = if self.mode == Mode::Gather { self.army_threat().map_or(rally, |t| t.0) } else { anchor };
        let spot = behind(intel, with_army, self.objective);
        crate::trace::say(|| {
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            let read = |p: Pos| intel.frame.as_read(p, w, h);
            format!("player {me}'s support: with {:?}, headed {:?}, to stand at {:?}", read(with_army), read(self.objective), read(spot))
        });
        let followers: Vec<u32> = g.world.units.iter().filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].support && self.kinds[u.kind].mobile && !self.is_scout(u.id)).map(|u| u.id).collect();
        self.follow_the_army(g, spot);
        let go: Vec<u32> = followers
            .into_iter()
            .filter(|&id| {
                let (u, f) = (g.world.unit(id).unwrap(), g.fighter(id).unwrap());
                !matches!(f.order, Order::Cast { .. }) && f.healing.is_none() && u.pos.dist(spot) > 3 * T && !matches!(&f.order, Order::AttackMove(p) if *p == spot)
            })
            .collect();
        if !go.is_empty() {
            order_to(g, self.home, &go, spot, true);
        }
    }

    /// Workers near a threat fight if that would win it, flee to another base if
    /// there is one, and otherwise fight anyway. They go back to work afterwards.
    /// (Whether they'd win against what the army's answering is tried, and if they wouldn't
    /// they don't fight: `workers_tried`.)
    ///
    /// `others` are the places of the other threats they're told of in the same second:
    /// whoever's nearer one of those isn't counted here or sent here, and nobody
    /// runs to a base where one of them is as long as there's another.
    fn workers(&mut self, g: &mut Game, intel: &Intel, threat: Option<(Pos, i64)>, others: &[Pos]) {
        let me = self.me;
        let Some((at, threat)) = threat else {
            for id in std::mem::take(&mut self.fighting_workers).into_iter().chain(std::mem::take(&mut self.fleeing_workers)) {
                g.resume_work(id);
            }
            self.forget(&[Q::Workers]);
            return;
        };
        // Only threats that workers can reach count as theirs to fight.
        let ground_threat = intel.seen.iter().any(|s| !s.flies && s.pos.dist(at) < 10 * T && intel.power[s.kind] > 0);
        let near: Vec<(i64, u32, usize)> = g
            .world
            .units
            .iter()
            .filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].worker && u.pos.dist(at) < 9 * T && g.jobs.contains_key(&u.id) && !self.is_scout(u.id))
            // Not the ones putting up buildings.
            .filter(|u| !matches!(g.tasks.get(&u.id), Some(Task::Build { .. } | Task::Constructing { .. } | Task::Resume { .. })))
            .map(|u| (u.pos.dist(at), u.id, u.kind))
            .collect();
        let defenders: i64 = self.at_home(g).iter().filter(|&&id| g.world.unit(id).is_some_and(|u| u.pos.dist(at) < 12 * T)).map(|&id| intel.unit_power(g, id)).sum();
        let towers: i64 = g.buildings.iter().filter(|b| b.owner == me && b.complete && g.building_center(b).dist(at) < 9 * T).map(|b| intel.building_power[b.kind]).sum();
        let held = defenders + towers;
        let tried = self.parties.workers.first().is_some_and(|w| w.0 == at);
        if held * 10 >= threat * 9 {
            // The army has it: workers already fighting carry on, nobody new joins.
            if tried {
                self.forget(&[Q::Workers]);
            }
            return;
        }
        let each = near.first().map_or(0, |n| intel.power[n.2] * 7 / 10);
        let need = threat * 12 / 10 - held;
        let nearest = |g: &Game, id: u32| others.is_empty() || g.world.unit(id).is_some_and(|u| others.iter().all(|o| o.dist(u.pos) >= at.dist(u.pos)));
        let already = self.fighting_workers.iter().filter(|&&id| nearest(g, id)).count() as i64;
        let enough = each > 0 && ground_threat && (near.len() as i64 + already) * each >= need;
        let elsewhere = g
            .buildings
            .iter()
            .filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty() && g.building_center(b).dist(at) > 16 * T)
            .map(|b| g.building_center(b))
            .max_by_key(|c| (others.iter().all(|o| o.dist(*c) > 16 * T), c.dist(at)));
        if tried {
            let want = if ground_threat && each > 0 { (threat * 18 / 10 - held + each - 1) / each } else { 0 };
            self.workers_tried(g, intel, at, &near.iter().map(|n| n.1).collect::<Vec<_>>(), want as usize, elsewhere);
            return;
        }
        if enough || (elsewhere.is_none() && ground_threat && each > 0) {
            // Just enough of the nearest, plus one.
            let count = if enough { ((need + each - 1) / each.max(1) + 1 - already).max(0) as usize } else { near.len() };
            let mut near = near;
            near.sort();
            let ids: Vec<u32> = near.iter().map(|n| n.1).filter(|id| !self.fighting_workers.contains(id)).take(count).collect();
            if !ids.is_empty() {
                order_to(g, self.home, &ids, at, true);
                self.fighting_workers.extend(ids);
            }
        } else if let Some(safe) = elsewhere {
            let ids: Vec<u32> = near.iter().map(|n| n.1).filter(|id| !self.fleeing_workers.contains(id) && !self.fighting_workers.contains(id)).collect();
            if !ids.is_empty() {
                order_to(g, self.home, &ids, safe, false);
                // Invisible, if they can be.
                for &id in &ids {
                    self.hide(g, id);
                }
                self.fleeing_workers.extend(ids);
            }
        }
        // Fighting workers that have finished their target go for the next.
        let idle: Vec<u32> = self.fighting_workers.iter().copied().filter(|&id| g.fighter(id).is_some_and(|f| f.order == Order::Idle && f.target.is_none()) && nearest(g, id)).collect();
        if !idle.is_empty() {
            order_to(g, self.home, &idle, at, true);
        }
        self.fighting_workers.retain(|id| g.world.unit(*id).is_some());
        self.fleeing_workers.retain(|id| g.world.unit(*id).is_some());
    }

    /// Turns a unit invisible, if it can now.
    fn hide(&self, g: &mut Game, id: u32) -> bool {
        let Some(u) = g.world.unit(id) else { return false };
        if g.invisible(id) {
            return false;
        }
        let Some(ai) = g.combat_kinds[u.kind].ability_where(|r| matches!(r, AbilityRules::Invisibility { .. })) else { return false };
        if !g.can_use(id, ai) {
            return false;
        }
        let name = g.combat_kinds[u.kind].abilities[ai].name.clone();
        g.cast(id, &name, CastTarget::Myself).is_ok()
    }

    /// Whether a kind can be invisible for nothing, with no research, until it attacks: a
    /// Veiled card's (design/cards.md, P5).
    fn veils(g: &Game, kind: usize) -> bool {
        g.combat_kinds[kind].abilities.iter().any(|a| a.research.is_none() && matches!(a.rules, AbilityRules::Invisibility { mana: 0, ticks: None }))
    }

    // ---- Four times a second ----

    /// Target choice, stepping back, and abilities, for every unit near an enemy.
    pub fn micro(&mut self, g: &mut Game, intel: &Intel) {
        let tick = g.world.tick;
        let me = self.me;
        let near = Near::new(g, &intel.seen);
        let retreating = matches!(self.mode, Mode::Retreat(_));
        // Health each enemy has left after the shots already promised this round.
        let mut left: Vec<i64> = intel.seen.iter().map(|s| s.hp).collect();
        // And after this side's attacks already under way, swings and shots in the
        // air, since hits land when the art says (2026-12-10) and a unit that picks
        // a target already doomed wastes its attack.
        let index: BTreeMap<u32, usize> = intel.seen.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
        let mut incoming = |target: Target, attack: AttackType, damage: i64| {
            if let Target::Unit(id) = target
                && let Some(&i) = index.get(&id)
                && let Some(u) = g.world.unit(id)
            {
                let def = g.unit_defenses(id, u.owner, u.kind)[type_index(attack)];
                left[i] -= damage * (1000 - def) / 1000;
            }
        };
        for (id, f) in &g.fighters {
            if g.world.unit(*id).is_some_and(|u| u.owner == me) {
                for sw in &f.swings {
                    incoming(sw.target, g.combat_kinds[sw.kind].attacks[sw.attack].kind, sw.damage);
                }
            }
        }
        for shot in g.shots.iter().filter(|s| s.owner == me) {
            incoming(shot.target, shot.attack.kind, shot.damage);
        }
        // Nor is what's dying of poison already worth another shot.
        for (i, s) in intel.seen.iter().enumerate() {
            if let Some(f) = g.fighter(s.id) {
                left[i] -= f.poisons.iter().filter(|p| p.2).map(|p| p.0 * (p.1 as i64).min(48)).sum::<i64>();
            }
        }
        // How many melee attackers are already on each enemy.
        let mut crowd: Vec<u32> = vec![0; intel.seen.len()];
        let mine: Vec<Me> = g
            .world
            .units
            .iter()
            .filter(|u| u.owner == me && !u.hidden)
            .map(|u| Me { id: u.id, kind: u.kind, pos: u.pos, hp: g.fighter(u.id).map_or(0, |f| f.hp), radius: g.world.kinds[u.kind].radius as i64 })
            .collect();
        let visible_buildings: Vec<(u32, Pos)> = g
            .buildings
            .iter()
            .filter(|b| b.owner != me && g.can_see(me, Target::Building(b.id)))
            .map(|b| (b.id, g.building_center(b)))
            .collect();
        // Spells go by what they'd come to (`casting`), with what's being cast already, and a
        // caster still walking up to its target counts too.
        let mut underway = self.underway(g);
        self.feel(g, &mine);
        self.sent.retain(|id, (a, t)| g.fighter(*id).is_some_and(|f| matches!(f.order, Order::Cast { ability, target } if (ability, target) == (*a, *t))));
        self.stalled.retain(|id, _| g.world.unit(*id).is_some());
        self.given_up.retain(|_, x| x.1 > tick);
        let mut reaches = reach::Reaches::default();
        if self.changes {
            self.take_forms(g, intel, &mine, &visible_buildings);
        }
        let menace = if self.by_danger { self.menaces(g, intel, &mine) } else { vec![1000; intel.seen.len()] };

        for m in &mine {
            let info = self.kinds[m.kind].clone();
            let Some(f) = g.fighter(m.id).cloned() else { continue };
            // (Nor one casting, which does nothing else till it's cast.) One on its way to cast
            // is left to it, though it thinks again on the way if it was sent from here, and not
            // by the player whose units these are.
            let walking = self.sent.get(&m.id).copied();
            if f.morph.is_some() || f.locked > 0 || (matches!(f.order, Order::Cast { .. }) && walking.is_none()) || f.casting.is_some() {
                continue;
            }
            // A unit that hides for nothing until it attacks is hidden whenever no enemy is in
            // its reach: at home, marching, scouting and raiding, as its card says. (The rest
            // hide just before a fight and in flight, below, when it costs them something.)
            if Self::veils(g, m.kind) && near.within(m.pos, info.range + m.radius + T).is_empty() {
                self.hide(g, m.id);
            }
            if (info.worker && !self.fighting_workers.contains(&m.id)) || self.is_scout(m.id) {
                continue;
            }
            // A raider keeps going until it's there, and comes back without stopping, but for
            // seeing off somebody weak who's upon it.
            let raider = self.raid_of(m.id);
            let sees_off = self.raid_fights(m.id);
            if let Some((home, target)) = raider
                && !sees_off
                && (home || m.pos.dist(target) > 9 * T)
            {
                continue;
            }
            let max_hp = g.max_hp(m.kind).max(1);
            let reach = info.range + m.radius;

            // (One that's changed form has nothing to do till it's told.)
            if self.changing.remove(&m.id) && info.mobile && matches!(f.order, Order::Idle) {
                order_to(g, self.home, &[m.id], self.goal(m.id), true);
            }

            // Deploying and packing up.
            if let Some(form) = info.deploys_to
                && !retreating
                && self.deploy(g, intel, m, form, &near, &visible_buildings)
            {
                continue;
            }
            if let Some(form) = info.packs_to {
                self.pack(g, intel, m, form, &near, &visible_buildings, tick);
            }

            // Spells and healing.
            if self.cast_best(g, intel, m, &near, &mine, &left, &mut underway, retreating, walking) || info.support {
                continue;
            }
            if !info.fighter && !info.worker {
                continue;
            }

            // Units stepping back: carry on until the time's up or nothing's near.
            if let Some(&until) = self.pulled.get(&m.id) {
                let danger = !near.within(m.pos, 5 * T).is_empty();
                if tick < until && danger {
                    continue;
                }
                self.pulled.remove(&m.id);
                self.pull_rest.insert(m.id, tick + 4 * TICKS_PER_SECOND as u64);
                order_to(g, self.home, &[m.id], self.goal(m.id), true);
            }
            // Mending: a hurt unit that heals fast by itself stays
            // out of reach until it's most of the way back.
            if self.mending.contains(&m.id) {
                if m.hp * 100 >= max_hp * MEND_UNTIL {
                    self.mending.remove(&m.id);
                    order_to(g, self.home, &[m.id], self.goal(m.id), true);
                } else {
                    let foes = near.within(m.pos, 8 * T);
                    if let Some(foe) = foes.iter().map(|&i| intel.seen[i].pos).min_by_key(|p| p.dist(m.pos)) {
                        let d = foe.dist(m.pos).max(1);
                        let away = Pos::new(m.pos.x + ((m.pos.x - foe.x) as i64 * 5 * T / d) as i32, m.pos.y + ((m.pos.y - foe.y) as i64 * 5 * T / d) as i32);
                        order_to(g, self.home, &[m.id], away, false);
                    } else if !matches!(f.order, Order::Idle) {
                        g.order_stop_units(&[m.id]);
                    }
                    continue;
                }
            }
            if retreating && self.army.contains(&m.id) {
                continue;
            }

            // One that's after something it can't get at strikes something else
            // (`reach`). (Not a raider: a raid's after workers, and goes home when it can't get
            // at any.)
            let turns = self.focus && info.mobile && !info.worker && raider.is_none();
            // Attacks that cost something: on while they're worth it. (Before what's near is
            // looked at: with nobody near, only buildings to strike, they never are.)
            self.pays(g, intel, m, &near, &mine, &left, max_hp);
            let close = near.within(m.pos, reach + 4 * T);
            if close.is_empty() {
                if turns {
                    self.strikes_instead(g, intel, m, &f, &near, &visible_buildings, &mut reaches);
                }
                continue;
            }
            let nearest = close.iter().map(|&i| intel.seen[i].pos.dist(m.pos) - m.radius).min().unwrap_or(i64::MAX);

            // Invisibility: to close in unseen, when the enemy is near but out of range.
            if nearest > info.range + T && nearest < 9 * T && !info.worker && self.mode != Mode::Gather {
                self.hide(g, m.id);
            }

            // Badly hurt, and it mends fast by itself: out of the
            // fight to mend, if others are there to carry on.
            if raider.is_none() && info.mobile && !info.worker && m.hp * 100 < max_hp * MEND_BELOW && Tactics::mends(g, m.kind) {
                let friends = mine.iter().filter(|o| o.id != m.id && self.kinds[o.kind].fighter && !self.mending.contains(&o.id) && o.pos.dist(m.pos) < 6 * T).count();
                if friends >= MEND_COVER {
                    self.mending.insert(m.id);
                    let foe = close.iter().map(|&i| intel.seen[i].pos).min_by_key(|p| p.dist(m.pos)).unwrap();
                    let d = foe.dist(m.pos).max(1);
                    let away = Pos::new(m.pos.x + ((m.pos.x - foe.x) as i64 * 5 * T / d) as i32, m.pos.y + ((m.pos.y - foe.y) as i64 * 5 * T / d) as i32);
                    order_to(g, self.home, &[m.id], away, false);
                    continue;
                }
            }

            // Stepping back when badly hurt, if others are there to carry on.
            let ranged = info.range >= 2 * T;
            // (Only with mana its spells don't want: blinking whenever it could
            // was worth nothing in even fights, 2026-12-22.)
            let blinks = Self::blink(g, m).filter(|_| Self::mana_to_blink(g, m));
            if self.pull_back
                && (ranged || blinks.is_some())
                && info.mobile
                && m.hp * 100 < max_hp * 35
                && nearest < 5 * T
                && self.pull_rest.get(&m.id).is_none_or(|&t| tick >= t)
            {
                let friends = mine.iter().filter(|o| o.id != m.id && self.kinds[o.kind].fighter && o.pos.dist(m.pos) < 5 * T).count();
                // Not worth it if poison will finish the unit anyway.
                let poison: i64 = f.poisons.iter().map(|p| p.0 * p.1 as i64).sum();
                // Nor if a healer is at hand: better to be healed where it stands.
                let healer = mine.iter().any(|o| o.pos.dist(m.pos) < 7 * T && g.combat_kinds[o.kind].heals().is_some() && g.fighter(o.id).is_some_and(|h| h.mana > 5_000));
                if friends >= 3 && poison * 2 < m.hp && !healer {
                    let foe = close.iter().map(|&i| intel.seen[i].pos).min_by_key(|p| p.dist(m.pos)).unwrap();
                    let d = foe.dist(m.pos).max(1);
                    let away = Pos::new(m.pos.x + ((m.pos.x - foe.x) as i64 * 4 * T / d) as i32, m.pos.y + ((m.pos.y - foe.y) as i64 * 4 * T / d) as i32);
                    order_to(g, self.home, &[m.id], away, false);
                    if !Self::blink_away(g, m, foe) {
                        self.hide(g, m.id);
                    }
                    self.pulled.insert(m.id, tick + 2 * TICKS_PER_SECOND as u64);
                    continue;
                }
            }

            // Caught by something that can't reach as far as it: it blinks clear.
            if ranged && blinks.is_some() && !g.combat_kinds[m.kind].attacks.is_empty() {
                let caught = close
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| {
                        let k = &self.kinds[s.kind];
                        intel.power[s.kind] > 0 && k.range + 2 * T < info.range && s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64 <= k.range + T
                    })
                    .min_by_key(|s| s.pos.dist(m.pos));
                if let Some(s) = caught
                    && Self::blink_away(g, m, s.pos)
                {
                    continue;
                }
            }

            // Backing away between shots, from enemies that can't reach as far: fire, step
            // back while the weapon readies, fire again. (However fast they are: one that has
            // to stop to hit gets fewer blows in at what keeps stepping away, and closes only
            // while this unit stands to fire.)
            let was_kiting = self.kiting.remove(&m.id);
            if self.kite && ranged && info.mobile && !f.cooldowns.is_empty() {
                let chaser = close
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| {
                        let k = &self.kinds[s.kind];
                        let gap = s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64;
                        intel.power[s.kind] > 0 && k.range + T < info.range && gap <= k.range + 2 * T
                    })
                    .min_by_key(|s| s.pos.dist(m.pos));
                if let Some(s) = chaser {
                    // (It's the weapon that can hit the chaser that has to be readying: a unit
                    // with one for the ground and one for the air always has one of them ready.)
                    let cd = g.combat_kinds[m.kind].attacks.iter().zip(&f.cooldowns).filter(|(a, _)| a.hits(s.flies)).map(|(_, c)| *c as u64).min().unwrap_or(0);
                    // Time to step back is what's left once its attack has struck, since it
                    // stands still till then (2026-12-20).
                    let wait = f.swings.iter().map(|s| s.at).max().map_or(0, |at| at.saturating_sub(tick));
                    let d = s.pos.dist(m.pos).max(1);
                    let away = Pos::new(m.pos.x + ((m.pos.x - s.pos.x) as i64 * 3 * T / d) as i32, m.pos.y + ((m.pos.y - s.pos.y) as i64 * 3 * T / d) as i32);
                    // One that jumps cliffs doesn't step back over one: its weapon's ready again
                    // long before it's over and back.
                    let layer = &g.world.layers[g.world.kinds[m.kind].layer];
                    if cd > wait + MICRO_EVERY + 2 && (layer.hops().is_empty() || layer.line_open(m.pos, away)) {
                        order_to(g, self.home, &[m.id], away, false);
                        self.kiting.insert(m.id);
                        continue;
                    }
                }
            }

            if !self.focus || g.combat_kinds[m.kind].attacks.is_empty() {
                if was_kiting {
                    order_to(g, self.home, &[m.id], self.goal(m.id), true);
                }
                continue;
            }
            // A healer that fights mends whoever's in its reach between its
            // blows. (In even fights with a healer in them it left this side 6 points more of
            // its army than the other: 2026-12-22.)
            if self.mends_between_blows(g, m, &mine) {
                if f.order != Order::Hold {
                    g.order_hold(&[m.id]);
                }
                continue;
            }
            // Choosing a target.
            // A raider shoots workers while there are any to shoot.
            let workers_only = raider.is_some() && !sees_off && close.iter().any(|&i| !g.units[intel.seen[i].kind].gather.is_empty() && left[i] > 0);
            let attacks: Vec<(i64, i64, i64, usize, bool, bool)> = g.combat_kinds[m.kind]
                .attacks
                .iter()
                .map(|a| (g.unit_attack_range(m.id, me, m.kind, a), a.min_range, g.unit_attack_damage(m.id, me, m.kind, a), type_index(a.kind), a.hits(false), a.hits(true)))
                .collect();
            let current = match f.order {
                Order::Attack(Target::Unit(id)) => Some(id),
                _ => match f.target {
                    Some(Target::Unit(id)) => Some(id),
                    _ => None,
                },
            };
            let mut best: Option<(i64, usize, i64)> = None;
            // One that fights hand to hand strikes something in its reach if
            // its blow's ready, and gives up for a while on what it can't get any nearer to.
            let hand_to_hand = !ranged;
            let given_up = if hand_to_hand { self.gives_up(g, m, &f, info.range, tick) } else { None };
            let in_reach = |i: usize| {
                let s = &intel.seen[i];
                let gap = s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64;
                left[i] > 0 && attacks.iter().any(|a| (if s.flies { a.5 } else { a.4 }) && gap <= a.0 && gap >= a.1)
            };
            // One that shoots with only the harmless in its reach goes for what isn't.
            let harmless = |i: usize| menace[i] < 100;
            let closes_in = ranged && info.mobile && close.iter().any(|&i| in_reach(i) && harmless(i)) && !close.iter().any(|&i| in_reach(i) && !harmless(i));
            let ready = hand_to_hand && f.cooldowns.iter().any(|c| *c as u64 <= MICRO_EVERY) && close.iter().any(|&i| in_reach(i));
            for &i in &close {
                let s = &intel.seen[i];
                if left[i] <= 0 || (workers_only && g.units[s.kind].gather.is_empty()) || ((ready || given_up == Some(s.id)) && !in_reach(i)) {
                    continue;
                }
                if !in_reach(i) && !reaches.gets_at(g, me, m, Target::Unit(s.id)) {
                    continue;
                }
                let gap = (s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64).max(0);
                // The damage one hit of the best attack that fits would do.
                let Some(u) = g.world.unit(s.id) else { continue };
                let def = g.unit_defenses(s.id, u.owner, s.kind);
                let slack = if !ranged { 5 * T } else if closes_in && !harmless(i) { 4 * T } else { T };
                // (And what it would do with no defenses in the way.)
                let hit = attacks
                    .iter()
                    .filter(|a| (if s.flies { a.5 } else { a.4 }) && gap <= a.0 + slack && gap >= a.1)
                    .map(|a| (a.2 * (1000 - def[a.3]) / 1000, a.2))
                    .max();
                let Some((dmg, undefended)) = hit else { continue };
                if dmg <= 0 {
                    continue;
                }
                let score = if ranged {
                    // The most dangerous for the health it has left; a bonus for the
                    // target already chosen, and for one this shot would finish.
                    // (Danger to those it can hit: one with nobody about that it could can wait.)
                    let danger = |i: usize| (intel.power[intel.seen[i].kind] * menace[i] / 1000).max(20);
                    let mut sc = danger(i) * 1_000_000 / left[i].max(1);
                    // One whose shots burst counts what else is in the burst.
                    if info.blast > 0 {
                        for j in near.within(s.pos, info.blast + 3 * T / 2) {
                            let o = &intel.seen[j];
                            if j != i && left[j] > 0 && o.flies == s.flies && o.pos.dist(s.pos) - g.world.kinds[o.kind].radius as i64 <= info.blast {
                                sc += danger(j) * 1_000_000 / left[j].max(1) * 2 / 3;
                            }
                        }
                    }
                    // What this unit's hits do to it counts: the quickest to bring
                    // down for its danger, defenses and all.
                    sc = sc * dmg / undefended.max(1);
                    if current == Some(s.id) {
                        sc = sc * 12 / 10;
                    }
                    if left[i] <= dmg {
                        sc = sc * 15 / 10;
                    }
                    // Anything in range now comes far ahead of anything that isn't.
                    if gap > attacks.iter().map(|a| a.0).max().unwrap_or(0) || harmless(i) {
                        sc /= 1000;
                    }
                    sc
                } else {
                    // Melee: the nearest with room around it.
                    let room = ((g.world.kinds[s.kind].radius as i64 + m.radius) * 22 / (m.radius * 10)).clamp(2, 8) as u32;
                    if crowd[i] >= room && current != Some(s.id) {
                        continue;
                    }
                    let mut sc = 1_000_000_000 / (gap + T).max(1);
                    // (Of those about as near the one worth the more for its health.)
                    sc = sc * self.kinds[s.kind].dense.clamp(300, 1200).isqrt() / 24;
                    sc = sc * dmg / undefended.max(1);
                    if current == Some(s.id) {
                        sc = sc * 13 / 10;
                    }
                    sc
                };
                if best.is_none_or(|(b, _, _)| score > b) {
                    best = Some((score, i, dmg));
                }
            }
            if let Some((_, i, dmg)) = best {
                // Only a shot that's about to be fired counts against the target's
                // health, so the next unit to choose knows whether this one will have
                // finished it (with those under way, above).
                if f.cooldowns.iter().any(|c| *c as u64 <= MICRO_EVERY) {
                    left[i] -= dmg;
                }
                crowd[i] += 1;
                // A melee unit blinks onto what it's after, with enough of its side at hand.
                if let Some(leap) = blinks
                    && !ranged
                    && !retreating
                {
                    let s = &intel.seen[i];
                    let d = s.pos.dist(m.pos).max(1);
                    let short = m.radius + g.world.kinds[s.kind].radius as i64 + info.range / 2;
                    let go = d - short;
                    let friends = mine.iter().filter(|o| self.kinds[o.kind].fighter && o.pos.dist(m.pos) < 5 * T).count();
                    let foes = near.within(s.pos, 4 * T).iter().filter(|&&i| intel.power[intel.seen[i].kind] > 0).count();
                    if go > info.range + 3 * T / 2 && go <= leap && foes <= 2 * friends {
                        let to = Pos::new(m.pos.x + ((s.pos.x - m.pos.x) as i64 * go / d) as i32, m.pos.y + ((s.pos.y - m.pos.y) as i64 * go / d) as i32);
                        if Self::blink_to(g, m, to) {
                            continue;
                        }
                    }
                }
                let t = Target::Unit(intel.seen[i].id);
                if f.order != Order::Attack(t) {
                    g.order_attack(&[m.id], t);
                }
            } else if turns && self.strikes_instead(g, intel, m, &f, &near, &visible_buildings, &mut reaches) {
                continue;
            } else if (was_kiting || matches!(f.order, Order::Idle)) && f.target.is_none() && (self.army.contains(&m.id) || self.in_a_lot(m.id) || self.mode == Mode::Gather || raider.is_some() || self.guards_at(m.id).is_some()) && info.mobile && !info.worker {
                order_to(g, self.home, &[m.id], self.goal(m.id), true);
            }
        }
    }

    /// What a unit that fights hand to hand has given up going after for now, if anything:
    /// an enemy it's got no nearer to for half a second, with others in the way. (Under
    /// orders to attack one enemy it would push on at their backs for good.)
    fn gives_up(&mut self, g: &Game, m: &Me, f: &Fighter, range: i64, tick: u64) -> Option<u32> {
        if let Order::Attack(Target::Unit(id)) = f.order
            && let Some(u) = g.world.unit(id)
        {
            let gap = u.pos.dist(m.pos) - m.radius - g.world.kinds[u.kind].radius as i64;
            let e = self.stalled.entry(m.id).or_insert((id, gap, tick));
            if e.0 != id || gap <= range || gap < e.1 - T / 8 {
                *e = (id, gap, tick);
            } else if tick >= e.2 + 12 {
                self.given_up.insert(m.id, (id, tick + 36));
                self.stalled.remove(&m.id);
            }
        }
        self.given_up.get(&m.id).filter(|x| x.1 > tick).map(|x| x.0)
    }

    /// How far a unit can blink, if it can now.
    fn blink(g: &Game, m: &Me) -> Option<i64> {
        let ck = &g.combat_kinds[m.kind];
        let ai = ck.ability_where(|r| matches!(r, AbilityRules::Blink { .. }))?;
        g.can_use(m.id, ai).then(|| ck.abilities[ai].rules.range()).flatten()
    }

    fn blink_to(g: &mut Game, m: &Me, to: Pos) -> bool {
        let ck = &g.combat_kinds[m.kind];
        let Some(ai) = ck.ability_where(|r| matches!(r, AbilityRules::Blink { .. })) else { return false };
        let name = ck.abilities[ai].name.clone();
        g.cast(m.id, &name, CastTarget::Point(to)).is_ok()
    }

    /// Blinks straight away from something, if it lands well clear of it.
    fn blink_away(g: &mut Game, m: &Me, from: Pos) -> bool {
        let Some(leap) = Self::blink(g, m) else { return false };
        let d = from.dist(m.pos).max(1);
        let away = Pos::new(m.pos.x + ((m.pos.x - from.x) as i64 * leap / d) as i32, m.pos.y + ((m.pos.y - from.y) as i64 * leap / d) as i32);
        g.world.landing(m.id, away, leap).is_some_and(|p| p.dist(from) >= d + leap / 2) && Self::blink_to(g, m, away)
    }

    /// Whether a buff would do a unit some good now: what helps it fight, with an enemy
    /// about in its reach; what only speeds it up, with one still to get to.
    fn helps(&self, g: &Game, near: &Near, intel: &Intel, u: &autorts_sim::world::Unit, raises: &Raised) -> bool {
        let info = &self.kinds[u.kind];
        if u.hidden || !info.fighter {
            return false;
        }
        let r = g.world.kinds[u.kind].radius as i64;
        let gap = |i: usize| intel.seen[i].pos.dist(u.pos) - r - g.world.kinds[intel.seen[i].kind].radius as i64;
        let nearest = near.within(u.pos, info.range + raises.range + r + 8 * T).into_iter().map(gap).min();
        let Some(nearest) = nearest else { return false };
        let only_moves = Raised { move_percent: 0, ..*raises } == Raised::default();
        if only_moves { nearest > info.range + T && nearest < info.range + 8 * T } else { nearest <= info.range + raises.range + 2 * T }
    }
}
