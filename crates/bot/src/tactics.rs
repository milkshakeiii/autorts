//! The tactical layer: runs a side's units. It works from the units' numbers alone
//! (ranges, damage, abilities by kind), never their names, so it runs any faction.
//!
//! Once a second it decides the big things: gather the army or attack, where to,
//! whether to fall back, who defends, and whether workers fight or flee. Four times
//! a second it handles the small ones: who shoots what, who steps back, and which
//! abilities to use.
//!
//! There are two ways of deciding the big things. Bot v0 adds strengths up. Bot v1
//! (`sim`) tries the fight out first, on what this side knows (see `fight`):
//! - It attacks on knowing it's ahead: when the fight at the enemy's nearest
//!   base, against everything the enemy is reckoned to have and what shoots
//!   there, comes out decisively. Unseen, the enemy is reckoned to have made as
//!   much army as this side.
//! - It carries on while the fight's still worth it, and breaks off when it
//!   isn't, unless running would cost more than staying: that's tried too.
//! - Attacked, it meets the attack if that goes well and stands at its nearest
//!   main building if it doesn't.
//! - While it waits, it tries the enemy's whole army coming at it. If it would
//!   lose in the open it waits at home, among its buildings that shoot; if it
//!   would lose there too, it asks the build layer for more of them.
//!
//! Bot v2 (`level` 2) is bot v1 with eyes: a scout out all match (see `Eyes`),
//! and a few things that follow from knowing more. The enemy's workers count
//! as defenders while it has next to no army; with more bases than the enemy
//! is seen to have, a trade that's a little the better will do; an attack
//! called off can be tried again after a minute and a half; and units that
//! are boxed in at home are left out of the reckoning.

use std::collections::{BTreeMap, BTreeSet};

use autorts_sim::combat::{AbilityInfo, AbilityRules, CastTarget, Fighter, Order, Raised, Target};
use autorts_sim::data::{AttackType, BuffOn, Resource, Targets};
use autorts_sim::game::{Game, Task};
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{Layer, NEIGHBOURS, Pos, TILE, downhill, flow_field, step_ok};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::build::{far_way, tile_facing};
use crate::fight::{Answer, Prediction, Side, SimBuilding, SimUnit, Trial, escape, predict};
use crate::intel::{Intel, Seen};
use crate::planner::worth;

// Bot v5's own (level 5), each part of it in a file of its own: what the army does (`field`),
// the raids and the scouts; what they all go by: who does what (`jobs`), the threats at home
// one by one (`parties`), and ways across the map that keep clear of the enemy (`route`); and
// what a caster's mana goes on (`casting`).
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
#[cfg(test)]
mod trial;

pub use field::Ends;

use casting::Hurt;
use jobs::Job;

const T: i64 = TILE as i64;
/// How often the small decisions are made, in ticks.
pub(crate) const MICRO_EVERY: u64 = 6;
/// From level 4, how well a fight at home has to come out for the army to
/// count as enough: the enemy has to lose at least this much for every 100
/// this side does.
const HOLD: u32 = 100;
/// From level 5, of what an enemy that's all in could have besides what's known of its army, the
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
/// Bots v4 and v5 are taken for it in one of twenty by then and in one of four at 2:30, till
/// their second base has been seen: by 3:30 in one of ten and one of twenty-five. Twice the lead
/// was no better against either: 2026-12-23.)
const ALL_IN_LEAD: u64 = 30;
/// From level 5, an enemy that's seen to have a tenth more than it was reckoned at, unseen part
/// and all, was reckoned too low: for this many seconds as much is taken for granted as bot v4
/// does (`Tactics::safety`). But not for the first few fighters, worth `FEW` or less.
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
/// From level 4: how many seconds ahead the enemy's army is reckoned, when
/// asking whether this side's is enough to hold its base (`Tactics::safety`).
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

/// Mending (level 3): a unit that mends fast leaves the fight below this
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
    /// What it does in a second with its best attack, in thousandths of a point of health.
    dps: i64,
    /// How far round its target its best attack hits.
    blast: i64,
    /// What a point of its health is worth, in thousandths of a resource.
    dense: i64,
}

/// A scout from level 2 to 4. The map is kept in squares, each with when it was
/// last in sight, and a scout goes wherever is worth seeing and has gone
/// longest unseen (allowing for how far off it is): around the enemy's
/// buildings, and the spots where bases go. It keeps clear of whatever could
/// hit it, and gives up for a while on a square it can't get near. With
/// nothing gone stale it watches the enemy's base from the way in, as near as
/// is safe: what's made there is seen as it comes out.
#[derive(Clone, Debug)]
struct Eyes {
    /// The square it's going to look at.
    target: Option<(i32, i32)>,
    /// When it was last sent on, for telling when it's stuck.
    since: u64,
    /// Keeping clear of something until then.
    shy_until: u64,
    /// Its health a second ago.
    hp: i64,
}

/// The side of a square of the map as scouts keep it, in tiles.
const LOOK: i32 = 6;

/// The scouts' squares: the map cut into squares `LOOK` tiles a side.
///
/// Below level 4 they're counted from the map's north-west corner. On a map
/// that isn't a whole number of squares across, its two ends then fall in the
/// squares differently: Two fronts is 128 tiles wide, and its west base lay in
/// four columns of squares where its east base lay in five. The scout with more
/// squares to look at saw more, and its side, knowing of more, held back from
/// making workers for longer (see `Tactics::watch`).
///
/// From level 4 they're laid out from the middle of the map, a line between two
/// squares running through it each way. So a map that's its own image, mirrored
/// or turned half way round, has the same squares at both ends; and what's done
/// with a square (where its middle is, whether that's in sight, which squares
/// are about a point) is done the same way round from either end.
#[derive(Clone, Copy)]
pub(crate) struct Squares {
    /// The map's size, in sub-pixels.
    size: (i32, i32),
    /// How far north and west of the map's corner the squares' corner lies.
    shift: (i32, i32),
    centred: bool,
}

impl Squares {
    pub(crate) fn of(g: &Game, centred: bool) -> Squares {
        let size = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
        let q = LOOK * TILE;
        let shift = if centred { ((q - size.0 / 2 % q) % q, (q - size.1 / 2 % q) % q) } else { (0, 0) };
        Squares { size, shift, centred }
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

    /// The squares a point is in: more than one, from level 4, for a point
    /// on the line between them.
    pub(crate) fn at(&self, p: Pos) -> Vec<(i32, i32)> {
        if !self.centred {
            return vec![(p.tile().0 / LOOK, p.tile().1 / LOOK)];
        }
        let (a, b) = (self.of_point(Pos::new(p.x - 1, p.y - 1)), self.of_point(p));
        (a.1..=b.1).flat_map(|y| (a.0..=b.0).map(move |x| (x, y))).collect()
    }

    /// The middle of a square: from level 4, of as much of it as is on the map.
    pub(crate) fn middle(&self, c: (i32, i32)) -> Pos {
        if !self.centred {
            let (w, h) = (self.size.0 / TILE, self.size.1 / TILE);
            return Pos::tile_center((c.0 * LOOK + LOOK / 2).min(w - 1), (c.1 * LOOK + LOOK / 2).min(h - 1));
        }
        let q = LOOK * TILE;
        let mid = |c: i32, shift: i32, size: i32| ((c * q - shift).max(0) + ((c + 1) * q - shift).min(size)) / 2;
        Pos::new(mid(c.0, self.shift.0, self.size.0), mid(c.1, self.shift.1, self.size.1))
    }

    /// The tiles at a square's middle: the tile it's in, or, from level 4, the
    /// tiles it lies between, four of them where the whole square is on the map.
    pub(crate) fn middle_tiles(&self, c: (i32, i32)) -> Vec<(i32, i32)> {
        let m = self.middle(c);
        let (x1, y1) = m.tile();
        if !self.centred {
            return vec![(x1, y1)];
        }
        let (x0, y0) = Pos::new(m.x - 1, m.y - 1).tile();
        (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))).collect()
    }

    /// Whether a square's middle is in a player's sight: every tile at it.
    pub(crate) fn in_sight(&self, g: &Game, player: u8, c: (i32, i32)) -> bool {
        self.middle_tiles(c).into_iter().all(|(x, y)| g.visible(player, x, y))
    }

    /// The squares within so many tiles of a point, north, south, east or west.
    pub(crate) fn about(&self, at: Pos, tiles: i32) -> Vec<(i32, i32)> {
        let (lo, hi) = if self.centred {
            let r = tiles * TILE;
            (self.of_point(Pos::new(at.x - r, at.y - r)), self.of_point(Pos::new((at.x + r).min(self.size.0) - 1, (at.y + r).min(self.size.1) - 1)))
        } else {
            let (w, h) = (self.size.0 / TILE, self.size.1 / TILE);
            let (cx, cy) = at.tile();
            (((cx - tiles).max(0) / LOOK, (cy - tiles).max(0) / LOOK), ((cx + tiles).min(w - 1) / LOOK, (cy + tiles).min(h - 1) / LOOK))
        };
        (lo.1..=hi.1).flat_map(|y| (lo.0..=hi.0).map(move |x| (x, y))).collect()
    }
}
/// After a scouting worker is given work again by an order, how long before
/// another worker is sent to scout, in seconds.
const RECALLED: u64 = 90;

/// A raid, from level 3: a few fast units sent at the enemy's workers while
/// the enemy's army is away from them. They go straight there, or round by a
/// corner of the map (fliers, and anything whose straight way passes the
/// enemy's army or what shoots), shoot workers first, and leave when
/// something that would beat them turns up or the workers are gone. (Henry,
/// 2026-12-07: "harassing workers".)
#[derive(Clone, Debug)]
struct Raid {
    units: BTreeSet<u32>,
    /// The enemy's worker line.
    target: Pos,
    /// A corner to go by on the way, for fliers.
    via: Option<Pos>,
    /// When it got there.
    arrived: Option<u64>,
    /// When a worker was last in sight there.
    workers_seen: u64,
    /// On its way back.
    home: bool,
    /// It left because there were no workers left to shoot.
    dry: bool,
}

/// The fights a side asks about ahead of time (`Tactics::asks_ahead`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Q {
    /// Would the army hold its base? (`Tactics::safety`)
    Safety,
    /// Is the raid in over its head?
    Raid,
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
struct AttackAsked {
    /// The base to go for, and whether the two fights were asked about
    /// (`AttackPlan`). `None`: no base to go for.
    plan: Option<(Pos, bool, bool)>,
    outmatched: Asked,
    at_home: Asked,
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
/// the other. From level 4 it's the tile as this side reads the map
/// (`Intel::tile_of`).
pub(crate) fn behind(intel: &Intel, with_army: Pos, headed: Pos) -> Pos {
    let d = with_army.dist(headed).max(1);
    let back = if d > 3 * T { 2 * T } else { 0 };
    let spot = Pos::new(with_army.x - ((headed.x - with_army.x) as i64 * back / d) as i32, with_army.y - ((headed.y - with_army.y) as i64 * back / d) as i32);
    let (tx, ty) = intel.tile_of(spot);
    Pos::tile_center(tx, ty)
}

/// Whether a place is inside a block of tiles (`(x, y, w, h)`, a building's).
/// From level 4 (`alike`) a place exactly on its edge is inside it, whichever
/// edge. Before, its west and north edges were and its east and south ones
/// weren't: the middle of a group of towers can be on one, and then an army
/// told to wait there stood out in front of the building from one end of a
/// map, and on its wall from the other.
pub(crate) fn in_or_on(to: Pos, (x, y, w, h): (i32, i32, i32, i32), alike: bool) -> bool {
    let past = if alike { 1 } else { 0 };
    let (x0, y0) = (x * TILE, y * TILE);
    to.x >= x0 && to.y >= y0 && to.x < x0 + w * TILE + past && to.y < y0 + h * TILE + past
}

/// The middle of some places, to a sub-pixel: `None` of none. From level 4
/// it's rounded as this side reads the map (`Frame::mean`), so that the middle
/// of one side's places is the twin of the middle of their twins. Before, it
/// was rounded down: west and north, whichever side took it. (A scout that
/// shied from two buildings at once went a sub-pixel differently from its
/// twin at the other end of Two fronts, 115 seconds into ten teams' matches:
/// the second thing `mirror::beside_its_image` found.)
fn middle_of(level: u8, intel: &Intel, places: impl Iterator<Item = Pos>) -> Option<Pos> {
    if level >= 4 { intel.frame.mean(places) } else { crate::frame::Frame::as_drawn().mean(places) }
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
/// From level 4 that's its `footing`. From level 5 it isn't one that's in a pocket, unless the
/// unit's in there too: the game drops an order to a place that can't be walked to. (On the
/// middle of an enemy's buildings there were three tiles open to big units, with no way in to
/// them. An army at the supply limit was sent there four times in two minutes, and stood at its
/// own front door with 2,000 in the bank, 2026-12-23.)
#[derive(Default)]
struct Feet(Vec<(usize, Pos, Vec<(i32, i32)>, Pos)>);

impl Feet {
    fn of(&mut self, g: &Game, by: (u8, Pos), id: u32, to: Pos) -> Pos {
        let Some(u) = g.world.unit(id).filter(|u| by.0 >= 4 && !g.world.kinds[u.kind].flies()) else { return to };
        let layer = g.world.kinds[u.kind].layer;
        let i = self.0.iter().position(|f| f.0 == layer).unwrap_or_else(|| {
            let near = footing(g, layer, to, by.1);
            let (shut, out) = if by.0 >= 5 { Feet::out_of_pockets(g, layer, to, near, by.1) } else { (Vec::new(), near) };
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

/// Orders units to move to a place, or to attack their way there. From level 4
/// each is sent to its `footing` (see `Feet`).
fn order_to(g: &mut Game, by: (u8, Pos), ids: &[u32], to: Pos, attack: bool) {
    let mut groups: Vec<(Pos, Vec<u32>)> = Vec::new();
    if by.0 >= 4 {
        let mut feet = Feet::default();
        for &id in ids {
            let at = feet.of(g, by, id, to);
            match groups.iter_mut().find(|(p, _)| *p == at) {
                Some((_, v)) => v.push(id),
                None => groups.push((at, vec![id])),
            }
        }
    } else {
        groups.push((to, ids.to_vec()));
    }
    for (at, ids) in groups {
        if attack {
            g.order_attack_move(&ids, at);
        } else {
            g.order_move_units(&ids, at);
        }
    }
}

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
    /// From level 3: the raid that's out, and when the next may go.
    raid: Option<Raid>,
    next_raid: u64,
    /// From level 3: hurt units keeping out of the fight until they've mended.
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
    /// Area spells cast lately: where, how wide, and until when not to repeat.
    clouds: Vec<(Pos, i64, u64)>,
    /// The walking path from home to the enemy's start, in tiles.
    path: Vec<(i32, i32)>,
    /// From level 4: that path measured the same from either end of the map,
    /// and the enemy's to this side's home as its own bot would measure it
    /// (`walk_between`).
    paths4: (Path, Path),
    kinds: Vec<KindInfo>,
    /// Units backing away between shots.
    kiting: BTreeSet<u32>,
    /// Whether to send a unit to look at the enemy's base now and then, a
    /// worker to begin with. On for a bot's side, and for a human player's
    /// from `tactics4` (Henry, 2026-12-12: "the player should always get the
    /// best unit micro, including scouting and harassing and so forth"). Off
    /// for a player's side before that, whose workers weren't the bot's to
    /// send away. (From level 2 that side still sent fighters: see
    /// `sends_scouts`.)
    pub scouting: bool,
    /// Whether there's a build layer to tell how big an army is wanted (see
    /// `safety`). A human player's side has none: the player builds.
    pub advises: bool,
    /// Which bot's tactical layer this is: 0, 1 or 2. (`sim` is on from 1.)
    pub level: u8,
    /// Something being tried out is switched on (bot v5x: see `Bot::new`).
    pub alt: bool,
    /// How each of this side's units has been hurt of late, from level 5.
    hurt: BTreeMap<u32, Hurt>,
    /// From level 5, the casters it's sent to cast something: what, and at what.
    sent: BTreeMap<u32, (usize, CastTarget)>,
    /// From level 5, units that fight hand to hand on their way to an enemy: which, how
    /// near they've got, and since when they've got no nearer. And what each has given up
    /// on, and until when.
    stalled: BTreeMap<u32, (u32, i64, u64)>,
    given_up: BTreeMap<u32, (u32, u64)>,
    /// Units out scouting: how far each has got (0 on its way in, then the legs of
    /// its lap) and when it was last sent on.
    scouts: BTreeMap<u32, (u8, u64)>,
    /// Scouts this side's AI sent out itself, rather than the player.
    own_scouts: BTreeSet<u32>,
    /// When a scout last got right up to the enemy's start.
    pub(crate) looked_at: Option<u64>,
    /// Scouts that don't fight, on their way home.
    returning: BTreeSet<u32>,
    /// What each scout is doing, from level 2: see `Eyes`.
    eyes: BTreeMap<u32, Eyes>,
    /// When each of the scouts' squares was last in sight, and the squares
    /// given up on for now (till when).
    seen_at: BTreeMap<(i32, i32), u64>,
    blocked: BTreeMap<(i32, i32), u64>,
    next_scout: u64,
    /// No worker is sent to scout before this: a scouting worker was given
    /// work again by an order (see `watch`).
    workers_wait: u64,
    rng: Rng,
    /// Whether fights are tried out before they're taken, and while they go on
    /// (see `fight`). Off for bot v0, which goes by adding up strengths.
    pub sim: bool,
    /// Which ticks `skirmish` makes its small decisions on, when they aren't its
    /// player's own: bot v4's tried fights put both their sides on the same ones
    /// (see `fight::Trial::run`).
    pub skirmish_phase: Option<u64>,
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
    /// When the army last set out.
    went_at: u64,
    /// Where each fighter was at the last check (every twenty seconds), and
    /// the ones that were told to go somewhere and haven't moved since: boxed
    /// in, most likely. From level 2 they're left out of the army's reckoning.
    was_at: BTreeMap<u32, Pos>,
    stuck: BTreeSet<u32>,
    /// Each fighter's health a second ago, and until when the army counts as
    /// under fire from something it can't see.
    health: BTreeMap<u32, i64>,
    shelled_until: u64,
    /// When to think about a fight at home again.
    next_defend: u64,
    /// Since when the attacking army has been closing up, and until when it
    /// won't stop to again: closing up is given twenty seconds, so a unit
    /// that can't come (boxed in at home, say) doesn't hold the army for good.
    closing_since: Option<u64>,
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
    /// From level 5, how the attacks have gone (for working on them).
    pub ends: field::Ends,
    /// Whether the enemy's faction has anything that makes a fighter. One with
    /// nothing (a campaign's nest and its guards) has made no army since the
    /// start: what's been seen of it is all there is (`enemy_worth`).
    enemy_trains: bool,
    /// From level 4, what the build layer says it could add to the army in
    /// the next twenty seconds (unit kinds), and how much matter it has
    /// coming in a second: what an enemy out of sight may be adding to its
    /// own army.
    pub potential: Vec<usize>,
    pub growth: u32,
    /// From level 5, what the build layer could make again in three quarters of a minute if
    /// this side's army were lost (unit kinds): with a bank and the places to spend it, an army
    /// at the supply limit is there to be traded away (`made_again`).
    pub remake: Vec<usize>,
    /// From level 4, for the build layer: whether the enemy's whole army, as
    /// it's reckoned, would come off the better against this side's at home.
    /// While that army's still at its own end of the map, what could be added
    /// in time counts too; once it's on its way (`incoming`), only what's
    /// there.
    pub exposed: bool,
    pub incoming: bool,
    /// From level 5, for `safety`: whether the enemy's put all it has into fighting now.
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
    /// From level 4: what the enemy could have made in fighters so far, in
    /// resources' worth, and how many workers it's taken to have (see
    /// `tally`).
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
    /// Whether choosing targets is on (a switch, for tests).
    pub focus: bool,
    /// Whether fights are asked about a second before their answers are
    /// wanted (bot v4's layer does), so they can be tried meanwhile on helper
    /// threads (`fight::use_helpers`) and a long one doesn't hold a tick up.
    /// (Henry, 2026-12-12, of the pauses: "If we can fix it with some kind of
    /// amortization or strictly time boxed thinking thread that [would] be
    /// good.") The army's big decisions are then made on a fight tried from
    /// where things stood a second before. What's asked and what's answered
    /// are the same with helper threads or without, so a match plays out the
    /// same in the window, in a replay and in the league.
    pub asks_ahead: bool,
    /// The fights asked about and not yet answered for.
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
    /// From level 5: who's scouting, raiding and guarding (the rest are the army's), the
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

/// The walking path from one home to the other as bot v4 measures it: the same
/// from either end of the map, turned round.
///
/// The older way (in `Tactics::new`) starts three tiles south of each home,
/// and where two ways on are as long as each other it takes the one that comes
/// first by the compass: east before south before west before north. So the
/// two players' paths weren't each other's image, and on Causeways, where each
/// main's two ways out are exactly as long, one player's army gathered at its
/// front door and the other's at its back. Here south and east are whichever
/// way the far home lies.
pub(crate) fn walk_between(g: &Game, from: Pos, to: Pos) -> Path {
    let Some(walk) = g.world.layers.iter().find(|l| l.mask == autorts_sim::terrain::WALK && l.clear == 0) else { return Vec::new() };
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
    /// Whether what's found is given in the order the enemies are listed
    /// (`Intel::alike`): see `within`.
    alike: bool,
}

impl<'a> Near<'a> {
    pub(crate) fn new(g: &Game, seen: &'a [Seen], alike: bool) -> Near<'a> {
        let w = (g.world.map.width() as i32 + CELL - 1) / CELL;
        let h = (g.world.map.height() as i32 + CELL - 1) / CELL;
        let at = |s: &Seen| Some(((s.pos.y / (CELL * TILE)).clamp(0, h - 1) * w + (s.pos.x / (CELL * TILE)).clamp(0, w - 1)) as usize);
        Near { seen, cells: autorts_sim::combat::Cells::new((w * h) as usize, seen.iter().map(at)), w, h, alike }
    }

    /// The indices of enemies within `r` of a point (centre to centre).
    ///
    /// From level 4 they come in the order the enemies are listed, which is
    /// the order they were made in. Before, they came as the grid is looked
    /// through, from its north-west square: and whoever takes "the best of
    /// these" takes the first of two as good, so of two enemies of a kind
    /// with the same health a unit shot the north-western one, at both ends
    /// of a map. (Most of what parted a match from its image after two and a
    /// half minutes was this: maps/README.md, "Found while drawing them",
    /// 3r.)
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
        if self.alike {
            out.sort_unstable();
        }
        out
    }
}

impl Tactics {
    pub fn new(g: &Game, intel: &Intel, seed: u64) -> Tactics {
        let mut rng = Rng::new(seed ^ 0x7ac7);
        let kinds = (0..g.units.len())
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
                    dps: ck.attacks.iter().map(|a| a.damage * TICKS_PER_SECOND as i64 / a.cooldown.max(1) as i64).max().unwrap_or(0),
                    blast: ck.attacks.iter().filter_map(|a| a.area.map(|r| r.1)).max().unwrap_or(0),
                    dense: worth(g, k) as i64 * 1_000_000 / ck.health.max(1),
                }
            })
            .collect();
        // The walking path to the enemy, for the rally point.
        let mut path = Vec::new();
        if let Some(walk) = g.world.layers.iter().find(|l| l.mask == autorts_sim::terrain::WALK && l.clear == 0) {
            // (Three tiles below each side's first building, as that side
            // reads the map where the bot plays alike from both starts.)
            let below = |home: Pos| {
                let (x, y) = intel.tile_of(home);
                (x, y + 3 * if intel.alike { intel.frame.signs().1 } else { 1 })
            };
            let (goal, start) = (below(intel.enemy_home), below(intel.home));
            let (goal, start) = (walk.nearest_open(goal.0, goal.1), walk.nearest_open(start.0, start.1));
            if let (Some(goal), Some(mut at)) = (goal, start) {
                let field = flow_field(walk, goal);
                path.push(at);
                while let Some(next) = downhill(walk, &field, at.0, at.1) {
                    at = next;
                    path.push(at);
                    if path.len() > 4000 {
                        break;
                    }
                }
            }
        }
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
            raid: None,
            next_raid: 0,
            mending: BTreeSet::new(),
            pulled: BTreeMap::new(),
            pull_rest: BTreeMap::new(),
            fighting_workers: BTreeSet::new(),
            fleeing_workers: BTreeSet::new(),
            last_busy: BTreeMap::new(),
            clouds: Vec::new(),
            path,
            paths4: (walk_between(g, intel.home, intel.enemy_home), walk_between(g, intel.enemy_home, intel.home)),
            kinds,
            kiting: BTreeSet::new(),
            scouting: false,
            advises: true,
            level: 0,
            alt: false,
            hurt: BTreeMap::new(),
            sent: BTreeMap::new(),
            stalled: BTreeMap::new(),
            given_up: BTreeMap::new(),
            scouts: BTreeMap::new(),
            own_scouts: BTreeSet::new(),
            eyes: BTreeMap::new(),
            seen_at: BTreeMap::new(),
            blocked: BTreeMap::new(),
            looked_at: None,
            returning: BTreeSet::new(),
            next_scout: (140 + rng.below(30)) * TICKS_PER_SECOND as u64,
            workers_wait: 0,
            rng,
            sim: false,
            skirmish_phase: None,
            target: None,
            next_think: 0,
            committed: false,
            defend_at: None,
            last_tried: None,
            made: BTreeSet::new(),
            made_worth: 0,
            retry: None,
            retry_at: 0,
            went_at: 0,
            was_at: BTreeMap::new(),
            stuck: BTreeSet::new(),
            health: BTreeMap::new(),
            shelled_until: 0,
            next_defend: 0,
            closing_since: None,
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
            growth: 0,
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
            focus: true,
            asks_ahead: false,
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

    /// Whether this is bot v5's layer, which decides in its own way (`field::decide5`) and
    /// goes by its table of who does what (`jobs`).
    fn own5(&self) -> bool {
        self.level >= 5
    }

    /// Asks for a fight to be tried (`asks_ahead`), for its answer a second on.
    ///
    /// (That's long enough for the biggest, now that from level 5 none is tried with more than
    /// `fight::AT_MOST`: reckoned on a machine eight times slower than the one it was measured
    /// on, with four helpers, 34 matches of up to 620 units waited four times in 430 minutes,
    /// a ninth of a second at most, where they'd waited 1234 times, for up to two seconds. With
    /// two seconds for those of over sixty units they waited twice, and bot v5 scored 46.6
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
            "player {}'s army: {:?}, the enemy's reckoned {:?}, needs {}, units {:?}, headed {:?} for {:?}, raid {:?} next {}, mending {:?}, stepped back {:?}, workers fighting {:?} fleeing {:?}, scouts {:?} {:?} {:?}, committed {}, last tried {:?}, made {} worth {}, retry {:?} {}, went {}, stuck {:?}, shelled {}, next {} {} {}, closing {:?} {}, holds back {}, towers {}, could add {:?} at {}, exposed {} incoming {} reckoned {}",
            self.me,
            self.mode,
            (self.enemy_workers, self.enemy_income, self.enemy_income_like_mine, self.enemy_made, self.enemy_rate, self.enemy_built, self.enemy_spent, self.enemy_unwatched),
            self.bar,
            self.army,
            read(self.objective),
            self.target.map(read),
            self.raid.as_ref().map(|r| (&r.units, read(r.target), r.via.map(read), r.arrived, r.workers_seen, r.home)),
            self.next_raid,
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
            self.went_at,
            self.stuck,
            self.shelled_until,
            self.next_think,
            self.next_defend,
            self.next_safety,
            self.closing_since,
            self.no_closing_until,
            self.hold_back,
            self.towers_wanted,
            self.potential,
            self.growth,
            self.exposed,
            self.incoming,
            self.reckoned
        ) + &if self.own5() { format!(", {}, {}, {}, enemy all in {} by places {:?}, lost {:?}", self.jobs.says(), self.parties.says(read), self.raids.says(read), self.all_in, self.places_made, self.enemy_lost) } else { String::new() }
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

    /// Where the army gathers: a little way along the path to the enemy, farther
    /// with every base taken.
    fn rally(&self, g: &Game, intel: &Intel) -> Pos {
        let path = if self.measures_alike() { &self.paths4.0 } else { &self.path };
        if path.is_empty() {
            return intel.home;
        }
        let bases = g.buildings.iter().filter(|b| b.owner == self.me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).count().max(1);
        let i = (16 + 8 * (bases - 1)).min(path.len() / 3).min(path.len() - 1);
        Pos::tile_center(path[i].0, path[i].1)
    }

    /// Whether the path to the enemy is measured the same from either end of
    /// the map (`walk_between`): from level 4.
    fn measures_alike(&self) -> bool {
        self.level >= 4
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
        middle_of(self.level, intel, towers.iter().copied()).unwrap_or(hall)
    }

    /// The army: every fighter that isn't scouting or raiding (or, from level 5, guarding).
    fn fighters(&self, g: &Game) -> Vec<u32> {
        let taken = |id: u32| if self.own5() { self.jobs.of(id).is_some() } else { self.scouts.contains_key(&id) || self.raiding(id) };
        g.world.units.iter().filter(|u| u.owner == self.me && !u.hidden && self.kinds[u.kind].fighter && !taken(u.id)).map(|u| u.id).collect()
    }

    /// Whether a unit is out on a raid, or on its way home from one.
    pub fn raiding(&self, id: u32) -> bool {
        self.raid_of(id).is_some()
    }

    /// Whether a unit's on its way home by itself, hurt: from a raid, or from scouting (from
    /// level 5). It has a raider's job for as long as that takes, but it's no raid.
    pub fn goes_home_hurt(&self, id: u32) -> bool {
        self.jobs.of(id) == Some(raids::HURT_ONES)
    }

    /// The raid a unit is on, if it's on one: whether it's on its way back, and where the
    /// enemy's workers are that it's after.
    fn raid_of(&self, id: u32) -> Option<(bool, Pos)> {
        if self.own5() {
            return self.raid_of5(id);
        }
        self.raid.as_ref().filter(|r| r.units.contains(&id)).map(|r| (r.home, r.target))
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
    /// From level 4 the middle isn't rounded, and of two units as near it the one
    /// nearer home is taken. A pair's middle is as near one of them as the other,
    /// and rounded down it was nearer the one to the west, or the north: the one
    /// in front from one end of a map and the one behind from the other.
    pub(crate) fn anchor(&self, g: &Game, ids: &[u32]) -> Option<Pos> {
        let ps: Vec<Pos> = ids.iter().filter_map(|&id| g.world.unit(id)).map(|u| u.pos).collect();
        if ps.is_empty() {
            return None;
        }
        let n = ps.len() as i64;
        if self.level >= 4 {
            let (sx, sy) = (ps.iter().map(|p| p.x as i128).sum::<i128>(), ps.iter().map(|p| p.y as i128).sum::<i128>());
            let off = |p: &Pos| (p.x as i128 * n as i128 - sx).pow(2) + (p.y as i128 * n as i128 - sy).pow(2);
            return ps.iter().copied().min_by_key(|p| (off(p), p.dist2(self.home)));
        }
        let c = Pos::new((ps.iter().map(|p| p.x as i64).sum::<i64>() / n) as i32, (ps.iter().map(|p| p.y as i64).sum::<i64>() / n) as i32);
        ps.into_iter().min_by_key(|p| p.dist2(c))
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
                // (Where it's been sent already: its footing, from level 4.)
                let sent = feet.of(g, (self.level, self.home), id, to);
                match &f.order {
                    Order::AttackMove(p) if *p == sent => false,
                    Order::Cast { .. } => false,
                    Order::Attack(_) => false,
                    _ => f.target.is_none() && u.pos.dist(to) > close,
                }
            })
            .collect();
        if !go.is_empty() {
            order_to(g, (self.level, self.home), &go, to, true);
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
            if self.own5() {
                self.raid_looks_out(g, intel);
            }
            self.micro(g, intel);
        }
        if let Some(who @ (Job::Raid(_), _)) = self.find_a_way(g, intel) {
            self.raid_walks_on(g, intel, who);
        }
    }

    /// For test fights with no bases: every fighter is the army, attacking toward
    /// `objective`, with only the small decisions made.
    pub fn skirmish(&mut self, g: &mut Game, intel: &mut Intel, objective: Pos) {
        let tick = g.world.tick;
        if !(tick + self.skirmish_phase.unwrap_or(self.turn as u64 * 3)).is_multiple_of(MICRO_EVERY) {
            return;
        }
        self.mode = Mode::Attack;
        self.objective = objective;
        self.army = self.fighters(g).into_iter().collect();
        self.pulled.retain(|id, until| *until > tick && g.world.unit(*id).is_some());
        self.clouds.retain(|c| c.2 > tick);
        intel.look(g);
        self.micro(g, intel);
    }

    // ---- Once a second ----

    fn decide(&mut self, g: &mut Game, intel: &mut Intel) {
        if self.own5() {
            return self.decide5(g, intel);
        }
        let tick = g.world.tick;
        let me = self.me;
        crate::trace::say(|| self.says(g, intel));
        if self.level >= 3 {
            self.run_raid(g, intel, tick);
            self.mending.retain(|id| g.world.unit(*id).is_some());
        }
        let fighters = self.fighters(g);
        if self.level >= 4 && self.sim && self.advises {
            // (Asked a second ago, with `asks_ahead`.)
            if let Some(p) = self.answer(Q::Safety) {
                self.exposed = !p.worth_it(HOLD);
            }
            if tick >= self.next_safety {
                self.next_safety = tick + 4 * TICKS_PER_SECOND as u64;
                self.safety(g, intel);
            }
        }
        let rally = if self.sim && self.hold_back { self.home_stand(g, intel) } else { self.rally(g, intel) };
        self.army.retain(|id| fighters.contains(id));
        self.pulled.retain(|id, until| *until > tick && g.world.unit(*id).is_some());
        self.clouds.retain(|c| c.2 > tick);
        let all_power = power(g, intel, &fighters);

        // The army and the reserve.
        if self.mode != Mode::Attack {
            self.army = fighters.iter().copied().collect();
        }
        let army: Vec<u32> = self.army.iter().copied().collect();
        let reserve: Vec<u32> = fighters.iter().copied().filter(|id| !self.army.contains(id)).collect();
        let anchor = self.anchor(g, &army);

        // Enemy strength around the army: units in sight, and buildings that shoot.
        let local_enemy = |at: Pos| -> i64 {
            let units: i64 = intel.seen.iter().filter(|s| s.pos.dist(at) < 12 * T && g.units[s.kind].gather.is_empty()).map(|s| s.power).sum();
            let towers: i64 = g
                .buildings
                .iter()
                .filter(|b| b.owner != me && b.complete && intel.known.contains_key(&b.id) && g.can_see(me, Target::Building(b.id)) && g.building_center(b).dist(at) < 11 * T)
                .map(|b| intel.building_power[b.kind])
                .sum();
            units + towers
        };

        if self.sim {
            self.think(g, intel, &fighters, &army, &reserve, anchor, rally, all_power);
        } else {
            match self.mode {
                Mode::Gather => {
                    let pl = g.player(me);
                    let maxed = pl.supply_used2 as f64 >= g.rules.max_supply * 2.0 * 0.92;
                    // Having looked at the enemy lately, it's enough to be clearly the
                    // stronger. Without that, wait for a big army.
                    let looked = self.looked_at.is_some_and(|t| tick < t + 40 * TICKS_PER_SECOND as u64);
                    let enough = (self.bar / 2).max(intel.enemy_power * 14 / 10);
                    let ready = if looked { all_power >= enough } else { all_power >= self.bar.max(intel.enemy_power * 13 / 10) };
                    // Strong enough on what's known, but it's old news: look first.
                    if self.scouting && !looked && all_power >= enough && self.scouts.is_empty() {
                        self.next_scout = self.next_scout.min(tick);
                    }
                    if intel.threat.is_none() && !fighters.is_empty() && (ready || maxed) {
                        self.mode = Mode::Attack;
                        self.army = fighters.iter().copied().collect();
                    }
                }
                Mode::Attack => {
                    match anchor {
                        None => self.mode = Mode::Gather,
                        Some(at) => {
                            let mine: i64 = army.iter().filter(|&&id| g.world.unit(id).is_some_and(|u| u.pos.dist(at) < 12 * T)).map(|&id| intel.unit_power(g, id)).sum();
                            let theirs = local_enemy(at);
                            // Falling back only works before the fight is joined: once
                            // the enemy is on top of the army, running just gets it shot
                            // in the back.
                            let joined = army.iter().filter(|&&id| g.world.unit(id).is_some_and(|u| intel.seen.iter().any(|s| s.pos.dist(u.pos) < 3 * T))).count();
                            if theirs > 0 && mine * 10 < theirs * 8 && joined * 4 < army.len() {
                                // Losing: fall back, and come again stronger.
                                self.bar = (self.bar * 13 / 10).max(theirs * 3 / 2);
                                self.mode = Mode::Retreat(tick + 25 * TICKS_PER_SECOND as u64);
                            } else if let Some((_, threat)) = intel.threat {
                                // A serious attack at home that the reserve can't handle: come back.
                                let home: i64 = power(g, intel, &reserve);
                                if threat * 10 > home * 12 && threat * 10 > all_power * 3 {
                                    self.mode = Mode::Gather;
                                }
                            }
                        }
                    }
                }
                Mode::Retreat(until) => {
                    let back = anchor.is_none_or(|at| at.dist(rally) < 6 * T);
                    if back || tick >= until {
                        self.mode = Mode::Gather;
                    }
                }
            }
        }

        // Orders for the army.
        // (The tile a place is in, here and below: from level 4, as this
        // side reads the map when the place is exactly on the line between
        // two tiles, `Intel::tile_of`.)
        let threat_at = intel.threat.map(|(p, _)| {
            let (tx, ty) = intel.tile_of(p);
            Pos::tile_center(tx, ty)
        });
        match self.mode {
            Mode::Gather => {
                self.objective = self.defend_at.or(threat_at).unwrap_or(rally);
                let mut close = if threat_at.is_some() || self.defend_at.is_some() { 2 * T } else { 3 * T + (fighters.len() as i64).min(60) * T / 12 };
                if self.level >= 3 && threat_at.is_none() {
                    // (Henry, 2026-12-07: "I'd prefer if the units sat still
                    // while idle rather than making jiggly clumps".) The place
                    // to stand is never inside a building, which nothing can
                    // get to: it's just outside, on the enemy's side.
                    let to = self.objective;
                    let area: i64 = fighters.iter().filter_map(|&id| g.world.unit(id)).map(|u| (g.world.kinds[u.kind].radius as i64).pow(2)).sum();
                    // (About the room the army takes up, standing together.)
                    let room = area.isqrt() * 13 / 10;
                    let inside = g.buildings.iter().filter(|b| b.owner == me).find(|b| in_or_on(to, (b.x, b.y, g.building_kinds[b.kind].w, g.building_kinds[b.kind].h), intel.alike));
                    if let Some(b) = inside {
                        let k = &g.building_kinds[b.kind];
                        let c = g.building_center(b);
                        let out = k.w.max(k.h) as i64 * T / 2 + T / 2 + room / 2;
                        let d = c.dist(intel.enemy_home).max(1);
                        let stand = Pos::new(c.x + ((intel.enemy_home.x - c.x) as i64 * out / d) as i32, c.y + ((intel.enemy_home.y - c.y) as i64 * out / d) as i32);
                        let (tx, ty) = intel.tile_of(stand);
                        if !g.world.is_blocked(tx, ty) {
                            self.objective = stand;
                        }
                    }
                    // Near enough is where the whole army has room: any nearer
                    // and they'd push at each other for a spot for ever. A unit
                    // that gets that near stops there.
                    let to = self.objective;
                    close = close.max(T + room);
                    let there: Vec<u32> = fighters
                        .iter()
                        .copied()
                        .filter(|&id| !self.scouts.contains_key(&id))
                        // (Sent to where it was a moment ago counts: the place moves a
                        // little as the army's room does.)
                        .filter(|&id| g.fighter(id).is_some_and(|f| f.target.is_none() && matches!(f.order, Order::AttackMove(p) if p.dist(to) <= T)) && g.world.unit(id).is_some_and(|u| u.pos.dist(to) <= close))
                        .collect();
                    if !there.is_empty() {
                        g.order_stop_units(&there);
                    }
                }
                if self.sim {
                    // Nobody chases off across the map: a fighter that's got far
                    // from where the army is wanted, and isn't at a base either,
                    // is called back, and comes without stopping to fight.
                    let to = self.objective;
                    let (strayed, rest): (Vec<u32>, Vec<u32>) = fighters.iter().copied().partition(|&id| {
                        g.world.unit(id).is_some_and(|u| {
                            self.kinds[u.kind].mobile
                                && !self.scouts.contains_key(&id)
                                && u.pos.dist(to) > 14 * T
                                && !g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(u.pos) < 10 * T)
                        })
                    });
                    let recall: Vec<u32> = strayed.into_iter().filter(|&id| !matches!(g.fighter(id).map(|f| &f.order), Some(Order::Move(p)) if *p == to)).collect();
                    if !recall.is_empty() {
                        order_to(g, (self.level, self.home), &recall, to, false);
                    }
                    self.send(g, &rest, to, close);
                } else {
                    self.send(g, &fighters, self.objective, close);
                }
            }
            Mode::Attack => {
                let at = anchor.unwrap_or(rally);
                let target = match self.target.filter(|_| self.sim) {
                    Some(t) => t,
                    None => intel.attack_target(g, at),
                };
                // Keep together on the way: if the army is strung out and nothing's
                // in sight, close up on its middle first.
                let mut spread: Vec<i64> = army.iter().filter_map(|&id| g.world.unit(id)).filter(|u| self.kinds[u.kind].mobile).map(|u| u.pos.dist(at)).collect();
                spread.sort();
                let wide = spread.get(spread.len() * 4 / 5).copied().unwrap_or(0);
                let quiet = !intel.seen.iter().any(|s| s.pos.dist(at) < 12 * T);
                let limit = 6 * T + (army.len() as i64).min(80) * T / 8;
                let gathered = at.dist(target) < 10 * T;
                let mut close_up = quiet && wide > limit && !gathered;
                if self.sim {
                    if close_up && tick >= self.no_closing_until {
                        let since = *self.closing_since.get_or_insert(tick);
                        if tick >= since + 20 * TICKS_PER_SECOND as u64 {
                            self.no_closing_until = tick + 60 * TICKS_PER_SECOND as u64;
                            self.closing_since = None;
                        }
                    } else {
                        self.closing_since = None;
                    }
                    close_up &= tick >= self.no_closing_until;
                }
                self.objective = if close_up { at } else { target };
                crate::trace::say(|| {
                    let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
                    format!("player {me} attacks: target {:?}, from {:?}, strung out {wide} of {limit}, quiet {quiet}, gathered {gathered}, closing up {close_up}", intel.frame.as_read(target, w, h), intel.frame.as_read(at, w, h))
                });
                self.attack_notes = format!(
                    "army {} reserve {} target {:?} anchor {:?} wide {}t limit {}t quiet {} gathered {} closing {} threat {:?} committed {}",
                    army.len(),
                    reserve.len(),
                    target.tile(),
                    at.tile(),
                    wide / T,
                    limit / T,
                    quiet,
                    gathered,
                    close_up,
                    threat_at.map(|t| t.tile()),
                    self.committed
                );
                self.send(g, &army, self.objective, 2 * T);
                // The reserve defends, or waits at the rally point until it's worth sending.
                if let Some(t) = threat_at {
                    self.send(g, &reserve, t, 2 * T);
                } else {
                    self.send(g, &reserve, rally, 4 * T);
                    let rp = power(g, intel, &reserve);
                    let ap = power(g, intel, &army);
                    if rp > 0 && (rp * 4 >= ap || rp >= self.bar / 2) {
                        self.army.extend(reserve.iter().copied());
                    }
                }
            }
            Mode::Retreat(_) => {
                self.objective = rally;
                let go: Vec<u32> = army
                    .iter()
                    .copied()
                    .filter(|&id| g.world.unit(id).is_some_and(|u| self.kinds[u.kind].mobile && u.pos.dist(rally) > 4 * T) && !matches!(g.fighter(id).map(|f| &f.order), Some(Order::Move(p)) if *p == rally))
                    .collect();
                if !go.is_empty() {
                    order_to(g, (self.level, self.home), &go, rally, false);
                }
            }
        }

        self.support(g, intel, anchor.unwrap_or(rally), rally);
        self.workers(g, intel, intel.threat, &[]);
        self.scout(g, intel, tick);
    }

    // ---- Fights tried out first (bot v1) ----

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
        let middle = |ps: &[Pos]| middle_of(self.level, intel, ps.iter().copied()).unwrap_or_default();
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
    /// estimate is halfway between that and what's known, if that's more.
    ///
    /// From level 5 it's a quarter of the way. (That's nearer the truth: with half, a gathered
    /// army that really was half as big again as the enemy's took it to be over 1.3 times what
    /// it was 62% of the time, with a quarter 22%, and one that was really the smaller took it
    /// for 0.68 and 0.64 of what it was. So a strong army that had lost sight of the enemy stood
    /// at home for fear of one that wasn't there: 56 matches, 2026-12-23. Nothing else that a
    /// side knows of told a hidden army from a beaten one any better: what it had killed, the
    /// enemy's money and its places to make an army, how lately it had been seen.)
    fn enemy_worth(&self, g: &Game, intel: &Intel, looked: bool) -> (u32, u32) {
        let known: u64 = intel.roster().map(|r| worth(g, r.kind) as u64 * r.hp.clamp(0, g.max_hp(r.kind)) as u64 / g.max_hp(r.kind).max(1) as u64).sum();
        let mirror = self.made_worth.saturating_sub(intel.killed_worth);
        // (From level 2 a look is trusted whoever made it: a human player's
        // scouts see as well as a bot's. And an enemy with nothing that makes
        // a fighter hasn't made as much army as this side, or any: Henry,
        // 2026-12-19, of five of his fighters waiting at home for ten minutes
        // across the map from a nest's eight guards, "it can easily win and
        // yet is doing nothing".)
        let part = if self.own5() { 4 } else { 2 };
        let est = if (looked && self.sends_scouts()) || !self.enemy_trains { known } else { known.max((known * (part - 1) + mirror) / part) };
        (known as u32, est as u32)
    }

    /// From level 4, every few seconds: adds up what the enemy could have
    /// made in fighters, two ways.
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
        // (From level 4 a building's or a patch's middle is its true middle.
        // Before, it was the middle of its middle tile, which for one an
        // even number of tiles across is its eastern or southern one: so a
        // patch just ten tiles from a base was counted from one end of a map
        // and not from the other, and the two bots reckoned each other's
        // incomes, and so each other's armies, differently.)
        let middle = |x: i32, y: i32, w: i32, h: i32| if intel.alike { Pos::new(x * TILE + w * TILE / 2, y * TILE + h * TILE / 2) } else { Pos::tile_center(x + w / 2, y + h / 2) };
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
        if self.level >= 5 {
            // The two sides' places side by side, each counted for what the others there let it
            // make: a Hall that trains every card makes none till there's a den to open them up.
            // (`enemy_made` takes it to turn out the dearest from the start. With that counted
            // this way too v5 won 48 in a hundred against itself without, twice over: it's an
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
        }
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

    /// From level 4: the most the enemy's army could be worth, both ways of
    /// `tally` allowing, less what's been seen to die.
    pub(crate) fn enemy_could_have(&self, intel: &Intel) -> (u64, u64) {
        let as_seen = self.enemy_income.saturating_sub(self.enemy_spent);
        // (One that's all in has the workers it was seen with, and not as many as this side: with
        // 60 in fighters left to it, it was reckoned at 2,700, for the 34 workers v5 had by then,
        // and v5 went on calling itself exposed. 2026-12-23.)
        let left = if self.all_in { as_seen } else { as_seen.max(self.enemy_income_like_mine.saturating_sub(self.enemy_spent_like_mine)) };
        (self.enemy_made.saturating_sub(intel.killed_worth), left.saturating_sub(intel.killed_worth))
    }

    /// Tries attacking an enemy base with these units: the nearest (the others
    /// are behind it, as a rule), or, `on_the_way`, the one it's headed for if
    /// that's still standing. Before setting out every unit counts, as if
    /// gathered up; on the way, those that are with the army.
    /// The enemy's whole army is taken to be there: every fighter remembered, and
    /// more of the same kinds to make up the estimate of its worth. Returns the
    /// base, and how the fight came out; `None` for the fight means nothing's
    /// known of the enemy's army to try it against.
    fn try_attack(&mut self, g: &Game, intel: &Intel, ids: &[u32], from: Pos, looked: bool, on_the_way: bool) -> Option<(Pos, Option<Prediction>)> {
        let plan = self.attack_plan(g, intel, ids, from, looked, on_the_way)?;
        let mut p = plan.first.map(|(mine, theirs)| predict(g, self.me, &mine, &theirs, 30, true));
        if let Some((mine, theirs)) = plan.with_workers
            && p.is_none_or(|p| p.decisive())
        {
            p = Some(predict(g, self.me, &mine, &theirs, 30, true));
        }
        Some((plan.centre, p))
    }

    /// What `try_attack` tries: the base, and the sides of its fights. `None`
    /// with no base of the enemy's known to go for.
    fn attack_plan(&self, g: &Game, intel: &Intel, ids: &[u32], from: Pos, looked: bool, on_the_way: bool) -> Option<AttackPlan> {
        // (From level 2 every unit still counts for the first while on the way:
        // the army's closing up.)
        let closing = self.level >= 2 && g.world.tick < self.went_at + 25 * TICKS_PER_SECOND as u64;
        let (keep, all) = (self.target.filter(|_| on_the_way), !on_the_way || closing);
        let mut bases = self.enemy_bases(g, intel);
        // (An enemy with nothing that makes a fighter is no match's other side
        // but a campaign's nest: it's where the map starts it, seen yet or not.
        // A scout that never gets that far past its guards isn't waited for.)
        if bases.is_empty() && !self.enemy_trains && !g.explored(self.me, intel.tile_of(intel.enemy_home).0, intel.tile_of(intel.enemy_home).1) {
            bases.push((intel.enemy_home, Vec::new()));
        }
        let (centre, towers) = match keep.and_then(|k| bases.iter().find(|(c, _)| c.dist(k) < 6 * T)) {
            Some(b) => b.clone(),
            None => bases.into_iter().min_by_key(|(c, _)| c.dist(from))?,
        };
        let able: Vec<u32> = ids.iter().copied().filter(|id| !self.stuck.contains(id)).collect();
        let mut mine = self.side_of(g, intel, &able, from, if all { i64::MAX } else { 20 * T });
        if all {
            // (Gathered up, for the trial.)
            let units: Vec<(usize, i64)> = mine.units.iter().map(|u| (u.kind, u.hp)).collect();
            mine.units = Tactics::placed(&units, from, self.facing(centre), Tactics::ties(intel));
        }
        // The army as it stands, moved to fourteen tiles short of the base.
        let d = centre.dist(from).max(1);
        let stand = if d > 14 * T { Pos::new(centre.x + ((from.x - centre.x) as i64 * 14 * T / d) as i32, centre.y + ((from.y - centre.y) as i64 * 14 * T / d) as i32) } else { from };
        let (dx, dy) = (stand.x - from.x, stand.y - from.y);
        let here = Side { units: mine.units.iter().map(|u| SimUnit { pos: Pos::new(u.pos.x + dx, u.pos.y + dy), ..*u }).collect(), buildings: Vec::new() };
        let nothing = AttackPlan { centre, first: None, with_workers: None };
        if here.units.is_empty() {
            return Some(nothing);
        }
        let army = self.enemy_force(g, intel, looked);
        if self.level < 2 {
            let Some(units) = army else { return Some(nothing) };
            let theirs = Side { units: Tactics::placed(&units, centre, self.facing(from), Tactics::ties(intel)), buildings: towers };
            return Some(AttackPlan { first: Some(Tactics::scaled(here, theirs)), ..nothing });
        }
        // From level 2 the enemy's workers count too, when its army alone
        // wouldn't hold: they'd be called out to fight. And with no army
        // known at all, after a look, it's the workers there are to beat.
        let workers: Vec<(usize, i64)> = intel.enemy_workers().filter(|&k| !g.combat_kinds[k].attacks.is_empty()).take(24).map(|k| (k, g.max_hp(k))).collect();
        let mut units = match army {
            Some(units) => units,
            None if looked && (!workers.is_empty() || !towers.is_empty()) => Vec::new(),
            None => return Some(nothing),
        };
        let mut plan = nothing;
        if !units.is_empty() || !towers.is_empty() {
            let theirs = Side { units: Tactics::placed(&units, centre, self.facing(from), Tactics::ties(intel)), buildings: towers.clone() };
            plan.first = Some(Tactics::scaled(here.clone(), theirs));
        }
        // (Only while it has next to no army: later they'd sooner run.)
        let (_, estimate) = self.enemy_worth(g, intel, looked);
        if !workers.is_empty() && !on_the_way && estimate < 300 {
            units.extend(workers);
            let theirs = Side { units: Tactics::placed(&units, centre, self.facing(from), Tactics::ties(intel)), buildings: towers };
            plan.with_workers = Some(Tactics::scaled(here, theirs));
        }
        Some(plan)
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
            // (From level 4, with none of its army seen but places to make
            // one: the cheapest fighter those places make, as many as it's
            // reckoned to have.)
            let faction = g.player(intel.enemy).faction;
            let seen = |b: usize| intel.buildings_seen.contains(&b) || (g.building_kinds[b].faction == faction && g.building_kinds[b].start_count > 0);
            let k = (0..g.units.len())
                .filter(|&u| g.units[u].faction == faction && g.units[u].gather.is_empty() && crate::intel::fights(g, u))
                .filter(|&u| g.units[u].requires.iter().all(|&r| seen(r)) && (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&u) && seen(b)))
                .min_by_key(|&u| (worth(g, u), u))
                .filter(|_| self.level >= 4 && estimate > 0)?;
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

    /// Units gathered in rows around a place. With `toward` (bot v4's), the
    /// rows are laid out as seen from the place looking that way, so two sides
    /// set facing each other are each other's image; without, the same way
    /// round by the compass wherever the other side is. Looking exactly along
    /// a row or a column, they're laid out as `ties` has it: the way this side
    /// reads the map (`Frame::signs`).
    pub(crate) fn placed(units: &[(usize, i64)], around: Pos, toward: Option<Pos>, ties: (i32, i32)) -> Vec<SimUnit> {
        let way = |to: i32, from: i32, tie: i32| match to.cmp(&from) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal => tie,
        };
        let (sx, sy) = toward.map_or((1, 1), |t| (way(t.x, around.x, ties.0), way(t.y, around.y, ties.1)));
        units.iter().enumerate().map(|(i, &(kind, hp))| SimUnit { kind, pos: Pos::new(around.x + sx * (i as i32 % 10 - 5) * TILE * 2 / 3, around.y + sy * (i as i32 / 10 - 3) * TILE * 2 / 3), hp }).collect()
    }

    /// Which way a tie goes where nothing else says: as this side reads the
    /// map, from level 4 (`Frame::signs`), and east and south before.
    fn ties(intel: &Intel) -> (i32, i32) {
        if intel.alike { intel.frame.signs() } else { (1, 1) }
    }

    /// Where a side laid out for a tried fight looks: at the other side, from
    /// level 4 (see `placed`).
    fn facing(&self, other: Pos) -> Option<Pos> {
        (self.level >= 4).then_some(other)
    }

    /// A big fight is tried at a smaller scale, the same on both sides. (From level 5 every
    /// fight that's tried is cut down as it's set up, `fight::AT_MOST`, and not here.)
    fn scaled(mut mine: Side, mut theirs: Side) -> (Side, Side) {
        if crate::fight::cuts_down() {
            return (mine, theirs);
        }
        let scale = (mine.units.len() + theirs.units.len()).div_ceil(90).max(1);
        if scale > 1 {
            mine.units.sort_by_key(|u| u.kind);
            theirs.units.sort_by_key(|u| u.kind);
            for side in [&mut mine, &mut theirs] {
                side.units = std::mem::take(&mut side.units).into_iter().step_by(scale).collect();
                side.buildings = std::mem::take(&mut side.buildings).into_iter().step_by(scale).collect();
            }
        }
        (mine, theirs)
    }

    /// Whether the army, where it stands, would lose to the enemy's whole army
    /// (as it's reckoned) coming at it in the open, with no buildings in it.
    /// `None` if there's nothing known to try it against.
    fn outmatched(&self, g: &Game, intel: &Intel, ids: &[u32], from: Pos, looked: bool) -> Option<bool> {
        Some(match self.outmatched_plan(g, intel, ids, from, looked)? {
            Ok(out) => out,
            Err((mine, theirs)) => self.outmatched_by(predict(g, self.me, &mine, &theirs, 20, true)),
        })
    }

    /// The fight `outmatched` tries (twenty seconds of it), or the answer
    /// where none is needed.
    fn outmatched_plan(&self, g: &Game, intel: &Intel, ids: &[u32], from: Pos, looked: bool) -> Option<Result<bool, Sides>> {
        // (From level 5 everybody counts, as if they'd gathered: they'd be there by the time it
        // came. By those who happened to stand near its middle, an army half as strong again as
        // the enemy's was held back a twelfth of the time: 2026-12-23.)
        let near = if self.own5() { i64::MAX } else { 15 * T };
        let mut mine = Side { units: self.side_of(g, intel, ids, from, near).units, buildings: Vec::new() };
        let units = self.enemy_force(g, intel, looked)?;
        if mine.units.is_empty() {
            return Some(Ok(true));
        }
        let d = from.dist(intel.enemy_home).max(1);
        let at = Pos::new(from.x + ((intel.enemy_home.x - from.x) as i64 * 12 * T / d) as i32, from.y + ((intel.enemy_home.y - from.y) as i64 * 12 * T / d) as i32);
        if self.own5() {
            let all: Vec<(usize, i64)> = mine.units.iter().map(|u| (u.kind, u.hp)).collect();
            mine.units = Tactics::placed(&all, from, self.facing(at), Tactics::ties(intel));
        }
        Some(Err(Tactics::scaled(mine, Side { units: Tactics::placed(&units, at, self.facing(from), Tactics::ties(intel)), buildings: Vec::new() })))
    }

    /// How that fight has to come out for the army to count as outmatched.
    fn outmatched_by(&self, p: Prediction) -> bool {
        !p.worth_it(if self.hold_back { 120 } else { 90 })
    }

    /// Whether the enemy's whole army (as it's reckoned), coming at the base
    /// where the army holds back, would win there too: against the army and
    /// the buildings that shoot there.
    fn beaten_at_home(&self, g: &Game, intel: &Intel, ids: &[u32], looked: bool) -> bool {
        match self.at_home_plan(g, intel, ids, looked) {
            Ok(beaten) => beaten,
            Err((mine, theirs)) => !predict(g, self.me, &mine, &theirs, 25, true).worth_it(130),
        }
    }

    /// The fight `beaten_at_home` tries (twenty-five seconds of it; beaten is
    /// when it isn't worth it at 130), or the answer where none is needed.
    fn at_home_plan(&self, g: &Game, intel: &Intel, ids: &[u32], looked: bool) -> Result<bool, Sides> {
        let Some(units) = self.enemy_force(g, intel, looked) else { return Ok(false) };
        let stand = self.home_stand(g, intel);
        // The army, as if gathered at the stand.
        let mine: Vec<(usize, i64)> = ids.iter().filter_map(|&id| Some((g.world.unit(id)?.kind, g.fighter(id)?.hp))).collect();
        let buildings = g.buildings.iter().filter(|b| b.owner == self.me && b.complete && intel.building_power[b.kind] > 0 && g.building_center(b).dist(stand) < 12 * T).map(|b| SimBuilding { kind: b.kind, x: b.x, y: b.y }).collect();
        let d = stand.dist(intel.enemy_home).max(1);
        let at = Pos::new(stand.x + ((intel.enemy_home.x - stand.x) as i64 * 13 * T / d) as i32, stand.y + ((intel.enemy_home.y - stand.y) as i64 * 13 * T / d) as i32);
        let buildings: Vec<SimBuilding> = buildings;
        if mine.is_empty() && buildings.is_empty() {
            return Ok(true);
        }
        Err(Tactics::scaled(Side { units: Tactics::placed(&mine, stand, self.facing(at), Tactics::ties(intel)), buildings }, Side { units: Tactics::placed(&units, at, self.facing(stand), Tactics::ties(intel)), buildings: Vec::new() }))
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

    /// From level 4, for the build layer: is this side's army enough? The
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
        // quarter with scouts on it (half of what's known, by worth, seen in
        // the last three quarters of a minute), and half without.
        let fresh: u64 = intel.roster().filter(|r| r.tick + 45 * sec >= tick).map(|r| worth(g, r.kind) as u64).sum();
        let (by_places, by_money) = self.enemy_could_have(intel);
        let unseen = by_places.min(by_money).saturating_sub(known as u64);
        // (Bot v5 takes a quarter as much for granted, and ten seconds' growth
        // where v4 takes thirty: v4 reckoned the enemy's army at twice what it
        // was, so it thought itself exposed half the time, and while it's
        // exposed it makes hardly any workers.)
        let calm = self.level >= 5;
        let part = if fresh * 2 >= known as u64 && known > 0 { 4 } else { 2 };
        // (Till it's found to have more than that.)
        if calm && known > FEW && known as u64 * 10 > self.reckoned as u64 * 11 {
            self.low_until = tick + FOUND_LOW_FOR * sec;
        }
        let low = calm && tick >= self.low_until;
        let mut estimate = known + (unseen / if low { part * 4 } else { part }) as u32;
        // (But not of an enemy that's all in. Of bot rush's army it knew of less than half, and
        // reckoned it at a third to a half of what it was for as long as it mattered: it put up
        // a second base and better buildings behind three fighters with nine on their way,
        // 2026-12-23.)
        if calm {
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
        }
        // (And an army that isn't here yet goes on growing: it's taken as it
        // could be half a minute on. This side's is counted with what it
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
        let sides = Tactics::scaled(Side { units: Tactics::placed(&mine, stand, self.facing(at), Tactics::ties(intel)), buildings }, Side { units: Tactics::placed(&units, at, self.facing(stand), Tactics::ties(intel)), buildings: Vec::new() });
        if self.asks_ahead {
            // (`decide` has the answer a second on.)
            self.ask(Q::Safety, g, &sides, 25, false);
        } else {
            self.exposed = !predict(g, me, &sides.0, &sides.1, 25, true).worth_it(HOLD);
        }
    }

    /// Whether a fight that's going badly is still better stayed in than run
    /// from: running is tried out too, and costs whatever gets caught.
    fn better_to_stay(&self, g: &Game, mine: &Side, theirs: &Side, fight: &Prediction) -> bool {
        if theirs.units.is_empty() {
            return false;
        }
        let run = escape(g, self.me, mine, theirs, 12);
        fight.mine_lost as i64 - fight.theirs_lost as i64 <= run.mine_lost as i64
    }

    /// An attack called off: no trying again until the army's a quarter
    /// stronger, or the enemy's is seen to be well down.
    fn call_off(&mut self, g: &Game, intel: &Intel, all_power: i64) {
        let (_, estimate) = self.enemy_worth(g, intel, false);
        self.retry = Some((all_power * 5 / 4, estimate));
        self.retry_at = g.world.tick;
    }

    /// Whether to go and attack, on how the attack tried came out (`tried`,
    /// as `try_attack` gives it); and if not, whether the army is safe out in
    /// front (`outmatched`) and at home (`beaten_at_home`), which are only
    /// asked when they're wanted.
    #[allow(clippy::too_many_arguments)]
    fn attack_decision(
        &mut self,
        g: &Game,
        intel: &Intel,
        fighters: &[u32],
        looked: bool,
        maxed: bool,
        all_power: i64,
        tried: Option<(Pos, Option<Prediction>)>,
        outmatched: impl FnOnce(&mut Tactics) -> Option<bool>,
        beaten_at_home: impl FnOnce(&mut Tactics) -> bool,
    ) {
        let tick = g.world.tick;
        let me = self.me;
        let sec = TICKS_PER_SECOND as u64;
        let pl = g.player(me);
        // With nothing known of the enemy's army, as bot v0 does: wait
        // for a big army, or a look that finds the enemy's small.
        let enough = (self.bar / 2).max(intel.enemy_power * 14 / 10);
        let big = if looked { all_power >= enough } else { all_power >= self.bar };
        let (_, estimate) = self.enemy_worth(g, intel, looked);
        // (From level 2, or a minute and a half has gone by: a side that
        // can't grow any more would otherwise wait for ever.)
        let again = self.retry.is_none_or(|(power, then)| all_power >= power || (estimate as u64) * 10 <= then as u64 * 7) || (self.level >= 2 && tick > self.retry_at + 90 * sec);
        let go = match tried {
            None | Some((_, None)) => {
                if self.sends_scouts() && !looked && all_power >= enough && self.scouts.is_empty() {
                    self.next_scout = self.next_scout.min(tick);
                }
                // (An enemy with nothing that makes a fighter has no more coming
                // than have been seen: once something of it has been, and none of
                // its army is known to be left, there's no bigger army to wait
                // for. Before that it's a scout's to look: an army sent blind
                // goes in one at a time as it's made.)
                let seen = !intel.kinds_seen.is_empty() || !intel.buildings_seen.is_empty();
                (if self.enemy_trains { big } else { tried.is_some() && seen }) && again
            }
            Some((_, Some(p))) => {
                self.last_tried = Some(p);
                // It would go well on what's known: a look would settle it.
                if !looked && self.sends_scouts() && self.scouts.is_empty() && all_power >= enough {
                    self.next_scout = self.next_scout.min(tick);
                }
                // With nothing more coming (no fighter made this last
                // minute), there's nothing to wait for: a good trade will do.
                let stagnant = tick > self.last_made + 60 * sec;
                // From level 2: with more bases than the enemy's seen to
                // have (after a look), time is on this side, and so is
                // wearing each other down. A trade that's a little the
                // better, and takes a bigger share of their army than
                // of this one, will do.
                let halls = |owner_is_me: bool| -> usize {
                    if owner_is_me {
                        g.buildings.iter().filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).count()
                    } else {
                        intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty()).count()
                    }
                };
                let richer = self.level >= 2 && looked && halls(true) > halls(false).max(1);
                let wearing = richer && p.worth_it(110) && p.theirs_lost as u64 * p.mine as u64 >= p.mine_lost as u64 * p.theirs as u64;
                (p.decisive() || (stagnant && p.worth_it(120)) || wearing) && again
            }
        };
        // At full supply there's nothing to wait for, as long as the fight
        // isn't a plain waste, or there's money enough to make the army again.
        let full = maxed && (tried.is_none_or(|t| t.1.is_none_or(|p| p.worth_it(100))) || pl.matter() >= 3000);
        if !(go || full) {
            // Not going: then is the army safe out in front, or should it
            // wait at home, with what shoots there?
            if let Some(out) = outmatched(self) {
                self.hold_back = out;
                self.towers_wanted = out && beaten_at_home(self);
            }
        }
        if go || full {
            self.hold_back = false;
            self.towers_wanted = false;
            self.committed = full && !go;
            self.target = tried.map(|t| t.0);
            self.retry = None;
            self.went_at = tick;
            self.mode = Mode::Attack;
            self.army = fighters.iter().copied().filter(|id| !self.stuck.contains(id)).collect();
            self.next_think = tick + 3 * sec;
        }
    }

    /// Once a second, with fights tried out: whether to attack, and where; whether
    /// to carry on; where to stand when attacked.
    ///
    /// The rule is to attack on knowing it's ahead. Going in takes a fight that
    /// comes out decisively, against everything the enemy is reckoned to have,
    /// at its base, with what shoots there. Carrying on takes only a fight that's
    /// still worth it, so the army doesn't turn round at every change of news.
    #[allow(clippy::too_many_arguments)]
    fn think(&mut self, g: &mut Game, intel: &mut Intel, fighters: &[u32], army: &[u32], reserve: &[u32], anchor: Option<Pos>, rally: Pos, all_power: i64) {
        let tick = g.world.tick;
        let me = self.me;
        let sec = TICKS_PER_SECOND as u64;
        let pl = g.player(me);
        let supply = pl.supply_used2 as f64 / (g.rules.max_supply * 2.0);
        let maxed = supply >= 0.92;
        if supply < 0.7 {
            self.committed = false;
        }
        for &id in fighters {
            if self.made.insert(id)
                && let Some(u) = g.world.unit(id)
            {
                self.made_worth += worth(g, u.kind) as u64;
                self.last_made = tick;
            }
        }
        let looked = self.looked_at.is_some_and(|t| tick < t + 40 * sec);
        if self.level >= 2 && (tick / sec).is_multiple_of(20) {
            let mut now: BTreeMap<u32, Pos> = BTreeMap::new();
            self.stuck.clear();
            for &id in fighters {
                let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { continue };
                let going = match &f.order {
                    Order::Move(p) | Order::AttackMove(p) => p.dist(u.pos) > 8 * T,
                    _ => false,
                };
                if going && self.kinds[u.kind].mobile && f.target.is_none() && self.was_at.get(&id).is_some_and(|was| was.dist(u.pos) < T) {
                    self.stuck.insert(id);
                }
                now.insert(id, u.pos);
            }
            self.was_at = now;
        }
        // Under fire from something out of sight (it outranges what the army
        // can see): a fighter hurt with no enemy in view anywhere near it.
        let mut now: BTreeMap<u32, i64> = BTreeMap::new();
        for &id in fighters {
            let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { continue };
            now.insert(id, f.hp);
            if self.health.get(&id).is_some_and(|&was| f.hp < was) && !intel.seen.iter().any(|s| intel.power[s.kind] > 0 && s.pos.dist(u.pos) < 9 * T) {
                self.shelled_until = tick + 4 * sec;
            }
        }
        self.health = now;
        let shelled = tick < self.shelled_until;
        // (With `asks_ahead`: what was asked in one mode is no use in another.)
        if self.mode != Mode::Gather {
            self.forget_gathering();
        }
        if self.mode != Mode::Attack {
            self.carry_asked = None;
            self.way_asked = None;
            self.forget(&[Q::CarryOn, Q::CarryOnRun, Q::OnTheWay]);
        }
        match self.mode {
            Mode::Gather => {
                // Attacked at home, or with the enemy's army coming up to this one:
                // meet it, unless that would go badly. Then stand at the nearest
                // main building, with whatever shoots there and the new units
                // coming out.
                let from = anchor.unwrap_or(rally);
                let coming = intel.threat.map(|t| t.0).or_else(|| {
                    let near: Vec<Pos> = intel.seen.iter().filter(|s| intel.power[s.kind] > 0 && g.units[s.kind].gather.is_empty() && s.pos.dist(from) < 14 * T).map(|s| s.pos).collect();
                    if near.len() >= 3 { middle_of(self.level, intel, near.iter().copied()) } else { None }
                });
                // Shelled from out of sight: what's doing it is most likely what
                // was last seen nearby. With nothing remembered there, the army
                // gets out from under it.
                let hidden = if shelled && coming.is_none() {
                    let about = self.enemy_about(g, intel, from, 14 * T, 22 * T, 40);
                    Some(middle_of(self.level, intel, about.units.iter().map(|u| u.pos)))
                } else {
                    None
                };
                let home = |s: &Tactics, at: Pos| g.buildings.iter().filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).map(|b| g.building_center(b)).min_by_key(|c| c.dist(at)).filter(|_| s.sim);
                if let Some(None) = hidden {
                    self.defend_at = home(self, from);
                    self.forget_gathering();
                    return;
                }
                let far = hidden.is_some();
                // (Only so far, though: the army isn't drawn out across the map
                // after whatever shows itself. Beyond reach of the gathering
                // place and the bases, it lets them come.)
                let leash = |at: &Pos| intel.threat.is_some() || at.dist(rally) < 12 * T || g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(*at) < 12 * T);
                let coming = coming.or(hidden.flatten()).filter(leash);
                if let Some(at) = coming {
                    if self.asks_ahead {
                        let stand = home(self, at);
                        self.defend_ahead(g, intel, fighters, at, far, stand);
                        return;
                    }
                    if tick >= self.next_defend {
                        self.next_defend = tick + 2 * sec;
                        let mine = self.side_of(g, intel, fighters, at, 18 * T);
                        let theirs = if far { self.enemy_about(g, intel, at, 14 * T, 14 * T, 40) } else { self.enemy_near(g, intel, at, 14 * T) };
                        // (Having fallen back, it takes a clearly better fight to come out again.)
                        let fallen_back = self.defend_at.is_some_and(|d| d.dist(at) > 4 * T);
                        self.defend_at = intel.threat.is_none().then_some(at);
                        if !theirs.is_empty() && !mine.units.is_empty() {
                            let p = predict(g, me, &mine, &theirs, 20, true);
                            self.last_tried = Some(p);
                            if !p.worth_it(if fallen_back { 110 } else { 80 }) && (fallen_back || !self.better_to_stay(g, &mine, &theirs, &p)) {
                                self.defend_at = home(self, at);
                            }
                        }
                    }
                    return;
                }
                self.defend_at = None;
                if self.asks_ahead {
                    self.gather_ahead(g, intel, fighters, from, looked, maxed, all_power);
                    return;
                }
                if self.level >= 2 && fighters.is_empty() && tick >= self.next_think {
                    // With no army at all, the build layer still wants to know
                    // whether the enemy has one.
                    self.next_think = tick + 5 * sec;
                    self.towers_wanted = self.beaten_at_home(g, intel, fighters, looked);
                }
                if fighters.is_empty() || tick < self.next_think {
                    return;
                }
                self.next_think = tick + 5 * sec;
                // (Every fighter counts, wherever it stands: they close up on the way.)
                let tried = self.try_attack(g, intel, fighters, from, looked, false);
                self.attack_decision(g, intel, fighters, looked, maxed, all_power, tried, |s| s.outmatched(g, intel, fighters, from, looked), |s| s.beaten_at_home(g, intel, fighters, looked));
            }
            Mode::Attack => {
                let Some(at) = anchor else {
                    self.mode = Mode::Gather;
                    return;
                };
                if self.asks_ahead {
                    self.attack_ahead(g, intel, army, at, looked, all_power);
                } else if tick >= self.next_think {
                    let theirs = self.enemy_near(g, intel, at, 14 * T);
                    if !theirs.is_empty() {
                        // In touch with the enemy: is this fight worth carrying on?
                        self.next_think = tick + 2 * sec;
                        let mine = self.side_of(g, intel, army, at, 14 * T);
                        let p = predict(g, me, &mine, &theirs, 20, true);
                        self.last_tried = Some(p);
                        // (An army sent at full supply takes more turning back.)
                        if !p.worth_it(if self.committed { 50 } else { 80 }) && !self.better_to_stay(g, &mine, &theirs, &p) {
                            self.mode = Mode::Retreat(tick + 25 * sec);
                            self.next_think = tick + 8 * sec;
                            self.call_off(g, intel, all_power);
                        }
                    } else {
                        // On the way: is it still worth going?
                        self.next_think = tick + 5 * sec;
                        match self.try_attack(g, intel, army, at, looked, true) {
                            Some((to, Some(p))) => {
                                self.last_tried = Some(p);
                                if p.wins() || p.worth_it(100) || self.committed {
                                    self.target = Some(to);
                                } else {
                                    self.mode = Mode::Gather;
                                    self.call_off(g, intel, all_power);
                                }
                            }
                            Some((to, None)) => self.target = Some(to),
                            None => self.target = None,
                        }
                    }
                }
                if self.mode == Mode::Attack
                    && let Some((_, threat)) = intel.threat
                {
                    // A serious attack at home that the reserve can't handle: come back.
                    let home: i64 = power(g, intel, reserve);
                    if threat * 10 > home * 12 && threat * 10 > all_power * 3 {
                        self.mode = Mode::Gather;
                        self.next_think = tick;
                    }
                }
            }
            Mode::Retreat(until) => {
                let back = anchor.is_none_or(|at| at.dist(rally) < 6 * T);
                if back || tick >= until {
                    self.mode = Mode::Gather;
                }
            }
        }
    }

    // ---- The same decisions with the fights asked about ahead of time ----
    //
    // With `asks_ahead` a fight isn't tried on the tick its answer is wanted.
    // It's asked about on one second's thinking and answered on the next:
    // set up from where things stand when it's asked, tried meanwhile (on a
    // helper thread if there are any), and acted on a second later, by which
    // time things have moved on a little. Everything a decision could want
    // is asked about together, so it's still one second late and not three;
    // some of those fights turn out not to be wanted. What the answers are
    // made of, and what's done with them, is as in `think`.

    /// What was asked about while gathered, and isn't wanted now.
    fn forget_gathering(&mut self) {
        self.defend_asked = None;
        self.attack_asked = None;
        self.forget(&[Q::Defend, Q::DefendRun, Q::Attack, Q::AttackWorkers, Q::Outmatched, Q::AtHome, Q::NoArmy]);
    }

    /// Whether a fight that's going badly is still better stayed in than run
    /// from, on what running was tried to cost (`better_to_stay`).
    fn stay(fight: &Prediction, run: Option<Prediction>) -> bool {
        run.is_some_and(|run| fight.mine_lost as i64 - fight.theirs_lost as i64 <= run.mine_lost as i64)
    }

    /// Something's coming, at `at`: meet it, or make the stand at home
    /// (`stand`)? Asked about every two seconds; the answer to the last
    /// asking is acted on here.
    fn defend_ahead(&mut self, g: &Game, intel: &Intel, fighters: &[u32], at: Pos, far: bool, stand: Option<Pos>) {
        let tick = g.world.tick;
        self.attack_asked = None;
        self.forget(&[Q::Attack, Q::AttackWorkers, Q::Outmatched, Q::AtHome, Q::NoArmy]);
        if let Some((fallen_back, ran)) = self.defend_asked.take() {
            let p = self.answer(Q::Defend).unwrap_or_default();
            let run = self.answer(Q::DefendRun).filter(|_| ran);
            self.last_tried = Some(p);
            self.defend_at = intel.threat.is_none().then_some(at);
            // (Having fallen back, it takes a clearly better fight to come out again.)
            if !p.worth_it(if fallen_back { 110 } else { 80 }) && (fallen_back || !Tactics::stay(&p, run)) {
                self.defend_at = stand;
            }
        }
        if tick >= self.next_defend {
            self.next_defend = tick + 2 * TICKS_PER_SECOND as u64;
            let mine = self.side_of(g, intel, fighters, at, 18 * T);
            let theirs = if far { self.enemy_about(g, intel, at, 14 * T, 14 * T, 40) } else { self.enemy_near(g, intel, at, 14 * T) };
            if !theirs.is_empty() && !mine.units.is_empty() {
                let fallen_back = self.defend_at.is_some_and(|d| d.dist(at) > 4 * T);
                // (Running is only weighed by an army that hasn't fallen back.)
                let ran = !fallen_back && !theirs.units.is_empty();
                let sides = (mine, theirs);
                self.ask(Q::Defend, g, &sides, 20, false);
                if ran {
                    self.ask(Q::DefendRun, g, &sides, 12, true);
                }
                self.defend_asked = Some((fallen_back, ran));
            } else {
                self.defend_at = intel.threat.is_none().then_some(at);
            }
        }
    }

    /// Gathered, with nothing coming: whether to go and attack. Asked about
    /// every five seconds, and decided a second on.
    #[allow(clippy::too_many_arguments)]
    fn gather_ahead(&mut self, g: &Game, intel: &Intel, fighters: &[u32], from: Pos, looked: bool, maxed: bool, all_power: i64) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        self.defend_asked = None;
        self.forget(&[Q::Defend, Q::DefendRun]);
        if fighters.is_empty() {
            // With no army at all, the build layer still wants to know
            // whether the enemy has one.
            self.attack_asked = None;
            self.forget(&[Q::Attack, Q::AttackWorkers, Q::Outmatched, Q::AtHome]);
            if let Some(p) = self.answer(Q::NoArmy) {
                self.towers_wanted = !p.worth_it(130);
            }
            if tick >= self.next_think {
                self.next_think = tick + 5 * sec;
                match self.at_home_plan(g, intel, fighters, looked) {
                    Ok(beaten) => self.towers_wanted = beaten,
                    Err(sides) => self.ask(Q::NoArmy, g, &sides, 25, false),
                }
            }
            return;
        }
        self.forget(&[Q::NoArmy]);
        if let Some(asked) = self.attack_asked.take() {
            // The answers to what was asked a second ago, put together as
            // `try_attack` has them: the fight with the workers called out
            // counts if the first came out well, or there wasn't one.
            let tried = asked.plan.map(|(centre, first, with_workers)| {
                let mut p = self.answer(Q::Attack).filter(|_| first);
                let called_out = self.answer(Q::AttackWorkers).filter(|_| with_workers);
                if called_out.is_some() && p.is_none_or(|p| p.decisive()) {
                    p = called_out;
                }
                (centre, p)
            });
            let (out, home) = (asked.outmatched, asked.at_home);
            self.attack_decision(
                g,
                intel,
                fighters,
                looked,
                maxed,
                all_power,
                tried,
                |s| match out {
                    Asked::Nothing => None,
                    Asked::Known(out) => Some(out),
                    Asked::Fight => s.answer(Q::Outmatched).map(|p| s.outmatched_by(p)),
                },
                |s| match home {
                    Asked::Nothing => false,
                    Asked::Known(beaten) => beaten,
                    Asked::Fight => s.answer(Q::AtHome).is_some_and(|p| !p.worth_it(130)),
                },
            );
            self.forget(&[Q::Attack, Q::AttackWorkers, Q::Outmatched, Q::AtHome]);
            return;
        }
        if tick < self.next_think {
            return;
        }
        self.next_think = tick + 5 * sec;
        // (Every fighter counts, wherever it stands: they close up on the way.)
        let plan = self.attack_plan(g, intel, fighters, from, looked, false);
        if let Some(plan) = &plan {
            if let Some(sides) = &plan.first {
                self.ask(Q::Attack, g, sides, 30, false);
            }
            if let Some(sides) = &plan.with_workers {
                self.ask(Q::AttackWorkers, g, sides, 30, false);
            }
        }
        // Not going, the army may be better off at home, and the base may
        // want more that shoots: asked about now too, in case.
        let outmatched = match self.outmatched_plan(g, intel, fighters, from, looked) {
            None => Asked::Nothing,
            Some(Ok(out)) => Asked::Known(out),
            Some(Err(sides)) => {
                self.ask(Q::Outmatched, g, &sides, 20, false);
                Asked::Fight
            }
        };
        let at_home = match self.at_home_plan(g, intel, fighters, looked) {
            Ok(beaten) => Asked::Known(beaten),
            Err(sides) => {
                self.ask(Q::AtHome, g, &sides, 25, false);
                Asked::Fight
            }
        };
        self.attack_asked = Some(AttackAsked { plan: plan.map(|p| (p.centre, p.first.is_some(), p.with_workers.is_some())), outmatched, at_home });
    }

    /// Out attacking, the army at `at`: carry on with the fight it's in, or
    /// with the way there? Asked about every two seconds in touch with the
    /// enemy and every five on the way; the answer to the last asking is
    /// acted on here.
    fn attack_ahead(&mut self, g: &Game, intel: &Intel, army: &[u32], at: Pos, looked: bool, all_power: i64) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        if let Some(ran) = self.carry_asked.take() {
            // In touch with the enemy: is this fight worth carrying on?
            let p = self.answer(Q::CarryOn).unwrap_or_default();
            let run = self.answer(Q::CarryOnRun).filter(|_| ran);
            self.last_tried = Some(p);
            // (An army sent at full supply takes more turning back.)
            if !p.worth_it(if self.committed { 50 } else { 80 }) && !Tactics::stay(&p, run) {
                self.mode = Mode::Retreat(tick + 25 * sec);
                self.next_think = tick + 8 * sec;
                self.call_off(g, intel, all_power);
                return;
            }
        }
        if let Some(to) = self.way_asked.take()
            && let Some(p) = self.answer(Q::OnTheWay)
        {
            // On the way: is it still worth going?
            self.last_tried = Some(p);
            if p.wins() || p.worth_it(100) || self.committed {
                self.target = Some(to);
            } else {
                self.mode = Mode::Gather;
                self.call_off(g, intel, all_power);
                return;
            }
        }
        if tick < self.next_think {
            return;
        }
        let theirs = self.enemy_near(g, intel, at, 14 * T);
        if !theirs.is_empty() {
            self.next_think = tick + 2 * sec;
            let mine = self.side_of(g, intel, army, at, 14 * T);
            let ran = !theirs.units.is_empty();
            let sides = (mine, theirs);
            self.ask(Q::CarryOn, g, &sides, 20, false);
            if ran {
                self.ask(Q::CarryOnRun, g, &sides, 12, true);
            }
            self.carry_asked = Some(ran);
        } else {
            self.next_think = tick + 5 * sec;
            match self.attack_plan(g, intel, army, at, looked, true) {
                Some(AttackPlan { centre, first: Some(sides), .. }) => {
                    self.ask(Q::OnTheWay, g, &sides, 30, false);
                    self.way_asked = Some(centre);
                }
                Some(plan) => self.target = Some(plan.centre),
                None => self.target = None,
            }
        }
    }

    /// The raid, once a second, from level 3. See `Raid`.
    fn run_raid(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        let sec = TICKS_PER_SECOND as u64;
        let me = self.me;
        let gathers: Vec<bool> = g.units.iter().map(|u| !u.gather.is_empty()).collect();
        let is_worker = |k: usize| gathers[k];
        // (With `asks_ahead`: what was asked about the raid a second ago.)
        let asked = self.asked.remove(&Q::Raid);
        if let Some(mut r) = self.raid.take() {
            r.units.retain(|id| g.world.unit(*id).is_some());
            let ids: Vec<u32> = r.units.iter().copied().collect();
            let Some(at) = self.anchor(g, &ids) else {
                // All lost: not again for a good while.
                self.next_raid = tick + 150 * sec;
                return;
            };
            if r.home {
                // Back among its own buildings, it's the army's again.
                if g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(at) < 12 * T) {
                    // (A worker line shot empty takes a while to fill again.)
                    self.next_raid = tick + if r.dry { 120 } else { 45 } * sec;
                    return;
                }
                self.raid = Some(r);
                return;
            }
            // (An attack on home doesn't call it back: the enemy's army being
            // away from its workers is the opening, and the raid's small.)
            // Something here that would cost more than it's worth: leave.
            // (Ten seconds of it would cost two fifths of the raid.)
            let costly = |p: Prediction| p.mine_lost as u64 * 10 > p.mine as u64 * 4;
            let mut back = asked.is_some_and(|a| costly(a.take()));
            let theirs = self.enemy_near(g, intel, at, 9 * T);
            if !theirs.is_empty() {
                let mine = Side { units: ids.iter().filter_map(|&id| Some((g.world.unit(id)?, g.fighter(id)?))).map(|(u, f)| SimUnit { kind: u.kind, pos: u.pos, hp: f.hp }).collect(), buildings: Vec::new() };
                if !self.asks_ahead {
                    back = costly(predict(g, me, &mine, &theirs, 10, true));
                } else if !back {
                    self.ask(Q::Raid, g, &(mine, theirs), 10, false);
                }
            }
            let (hp, max): (i64, i64) = ids.iter().filter_map(|&id| Some((g.fighter(id)?.hp, g.max_hp(g.world.unit(id)?.kind)))).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            back |= hp * 2 < max;
            if let Some(via) = r.via
                && at.dist(via) < 5 * T
            {
                r.via = None;
                order_to(g, (self.level, self.home), &ids, r.target, false);
            }
            if at.dist(r.target) < 7 * T && r.arrived.is_none() {
                r.arrived = Some(tick);
                r.workers_seen = tick;
            }
            if intel.seen.iter().any(|s| is_worker(s.kind) && s.pos.dist(r.target) < 12 * T) {
                r.workers_seen = tick;
            }
            // Nobody left to shoot, or it's been long enough.
            if let Some(since) = r.arrived {
                r.dry = tick > r.workers_seen + 6 * sec;
                back |= r.dry || tick > since + 75 * sec;
            } else {
                // (On the way: keep going, whatever was in the way.)
                let to = r.via.unwrap_or(r.target);
                let idle: Vec<u32> = ids.iter().copied().filter(|&id| g.fighter(id).is_some_and(|f| matches!(f.order, Order::Idle) && f.target.is_none())).collect();
                if !idle.is_empty() {
                    order_to(g, (self.level, self.home), &idle, to, false);
                }
            }
            if back {
                r.home = true;
                order_to(g, (self.level, self.home), &ids, intel.home, false);
            }
            self.raid = Some(r);
            return;
        }
        if tick < self.next_raid || tick < 150 * sec {
            return;
        }
        if self.mode != Mode::Gather || self.army_threat(intel).is_some() || self.looked_at.is_none() {
            return;
        }
        self.next_raid = tick + 10 * sec;
        // Who could go: fighters faster than anything of the enemy's that could
        // hit them, so they can always get away.
        let fighters = self.fighters(g);
        if fighters.len() < 6 {
            return;
        }
        let speed = |k: usize| g.world.kinds[k].speed as i64;
        let enemy_kinds: BTreeSet<usize> = intel.roster().map(|m| m.kind).chain(intel.seen.iter().map(|s| s.kind)).filter(|&k| intel.power[k] > 0 && !is_worker(k)).collect();
        let outruns = |k: usize| {
            let flies = g.combat_kinds[k].flies;
            enemy_kinds.iter().filter(|&&e| g.combat_kinds[e].attacks.iter().any(|a| a.hits(flies))).all(|&e| speed(k) * 100 >= speed(e) * 105)
        };
        let mut able: Vec<(i64, u32, usize)> = fighters
            .iter()
            .filter_map(|&id| Some((g.world.unit(id)?, g.fighter(id)?)))
            .filter(|(u, f)| {
                let k = &self.kinds[u.kind];
                k.mobile && k.deploys_to.is_none() && !self.stuck.contains(&u.id) && !self.mending.contains(&u.id) && f.hp * 10 >= g.max_hp(u.kind) * 7 && g.combat_kinds[u.kind].attacks.iter().any(|a| a.hits(false)) && outruns(u.kind)
            })
            .map(|(u, _)| (-speed(u.kind), u.id, u.kind))
            .collect();
        able.sort();
        let Some(&(_, _, lead)) = able.first() else {
            return;
        };
        let flies = g.combat_kinds[lead].flies;
        let all_power = power(g, intel, &fighters);
        let share = self.raid_share();
        let mut ids: Vec<u32> = Vec::new();
        let mut sum = 0;
        for &(_, id, k) in &able {
            let p = intel.unit_power(g, id);
            if g.combat_kinds[k].flies != flies || ids.len() >= 6 || (sum + p) * share > all_power {
                continue;
            }
            sum += p;
            ids.push(id);
        }
        if ids.len() < 2 {
            return;
        }
        // Where: an enemy base with workers and nothing that shoots (at these),
        // away from the enemy's army.
        let centre = |k: &crate::intel::Known| Pos::new(k.x * TILE + g.building_kinds[k.kind].w * TILE / 2, k.y * TILE + g.building_kinds[k.kind].h * TILE / 2);
        let towers: Vec<Pos> = intel.known.values().filter(|k| g.building_combat[k.kind].attacks.iter().any(|a| a.hits(flies))).map(centre).collect();
        // (Where its fighters were last seen, this last minute.)
        let army: Vec<Pos> = intel.roster().filter(|m| m.placed && m.tick + 60 * sec >= tick && intel.power[m.kind] > 0 && !is_worker(m.kind)).map(|m| m.pos).collect();
        // Only while the enemy's army is known to be somewhere else: some of it
        // seen in the last while, or its base looked at.
        let fresh = intel.roster().any(|m| m.placed && m.tick + 45 * sec >= tick && intel.power[m.kind] > 0 && !is_worker(m.kind)) || self.looked_at.is_some_and(|t| t + 60 * sec >= tick);
        if !fresh {
            return;
        }
        let halls = intel
            .known
            .values()
            .filter(|k| !g.building_kinds[k.kind].dropoff.is_empty())
            .map(centre)
            .filter(|c| !towers.iter().any(|t| t.dist(*c) < 10 * T))
            .filter(|c| !army.iter().any(|a| a.dist(*c) < 22 * T));
        let Some(hall) = halls.max_by_key(|c| (army.iter().map(|a| a.dist(*c)).min().unwrap_or(i64::MAX / 2), c.dist(intel.enemy_home), c.x, c.y)) else {
            return;
        };
        // The workers are between the main building and what they gather.
        let nodes: Vec<Pos> = g
            .nodes
            .iter()
            .filter(|n| n.remaining_milli > 0)
            .map(|n| Pos::new(n.rect.0 * TILE + n.rect.2 * TILE / 2, n.rect.1 * TILE + n.rect.3 * TILE / 2))
            .filter(|p| p.dist(hall) < 9 * T)
            .collect();
        let target = if nodes.is_empty() {
            hall
        } else {
            let patches = middle_of(self.level, intel, nodes.iter().copied()).unwrap_or(hall);
            middle_of(self.level, intel, [hall, patches].into_iter()).unwrap_or(hall)
        };
        // Fliers go round by a corner, whichever is further from the enemy's
        // army; so does anything whose straight way there passes the enemy's
        // army or what shoots.
        let from = self.anchor(g, &ids).unwrap_or(intel.home);
        let passes = |p: &Pos| {
            let (dx, dy) = ((target.x - from.x) as i64, (target.y - from.y) as i64);
            let along = (((p.x - from.x) as i64 * dx + (p.y - from.y) as i64 * dy) * 100 / (dx * dx + dy * dy).max(1)).clamp(0, 100);
            p.dist(Pos::new(from.x + (dx * along / 100) as i32, from.y + (dy * along / 100) as i32)) < 12 * T
        };
        let via = (flies || army.iter().chain(towers.iter()).any(passes)).then(|| {
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            let edge = |v: i32, most: i32| if v < most / 2 { 2 * TILE } else { most - 2 * TILE };
            let corners = [Pos::new(edge(from.x, w), edge(target.y, h)), Pos::new(edge(target.x, w), edge(from.y, h))];
            let clear = |c: &Pos| army.iter().chain(towers.iter()).map(|a| a.dist(*c)).min().unwrap_or(i64::MAX / 2);
            if clear(&corners[0]) >= clear(&corners[1]) { corners[0] } else { corners[1] }
        });
        for id in &ids {
            self.army.remove(id);
        }
        order_to(g, (self.level, self.home), &ids, via.unwrap_or(target), false);
        self.raid = Some(Raid { units: ids.into_iter().collect(), target, via, arrived: None, workers_seen: tick, home: false, dry: false });
    }

    /// Turns a unit into a scout: it goes to look at the enemy's base, runs a lap
    /// around the enemy's first building, and comes back, or turns back early if
    /// it gets hurt. Any unit that can move will do. (From level 5 one the player sent
    /// stays out looking, however hurt it is: it's theirs to spend.)
    pub fn make_scout(&mut self, g: &mut Game, intel: &Intel, id: u32) -> Result<(), &'static str> {
        self.can_scout(g, id)?;
        order_to(g, (self.level, self.home), &[id], intel.enemy_home, false);
        if self.own5() {
            self.own_scouts.remove(&id);
            self.put_on(g, intel, Job::Scout, &[id]);
        }
        self.scouts.insert(id, (0, g.world.tick));
        self.eyes.remove(&id);
        self.returning.remove(&id);
        self.army.remove(&id);
        self.fighting_workers.remove(&id);
        self.fleeing_workers.remove(&id);
        Ok(())
    }

    /// Whether this side sends scouts out itself. A bot does; from level 2 a
    /// human player's side does too (Henry, 2026-12-07: "why didn't my AI do
    /// any scouting (other than the units I told to scout)?"): only fighters,
    /// never workers, with `scouting` off, and as a bot does with it on.
    fn sends_scouts(&self) -> bool {
        self.scouting || self.level >= 2
    }

    /// Which bot's tactical layer this is to be. From 2 a scout goes out in the
    /// first minute, not the third, when this side sends them itself.
    pub fn set_level(&mut self, level: u8) {
        self.level = level;
        self.sim = level >= 1;
        if level >= 2 {
            self.next_scout = (40 + self.rng.below(10)) * TICKS_PER_SECOND as u64;
        }
    }

    /// The scouts' squares on this map: laid out from its middle from level 4
    /// (see `Squares`).
    fn squares(&self, g: &Game) -> Squares {
        Squares::of(g, self.level >= 4)
    }

    /// How much each square is worth seeing: around the enemy's first building
    /// and every building of the enemy's that's known, and the spots where
    /// bases go that aren't this side's.
    fn worth_seeing(&self, g: &Game, intel: &Intel) -> BTreeMap<(i32, i32), i64> {
        let me = self.me;
        let squares = self.squares(g);
        let mut worth: BTreeMap<(i32, i32), i64> = BTreeMap::new();
        let raise = |worth: &mut BTreeMap<(i32, i32), i64>, cells: Vec<(i32, i32)>, value: i64| {
            for c in cells {
                let v = worth.entry(c).or_default();
                *v = (*v).max(value);
            }
        };
        raise(&mut worth, squares.about(intel.enemy_home, 10), 10);
        for k in intel.known.values() {
            // (About its middle: below level 4, about its north-west tile.)
            let bk = &g.building_kinds[k.kind];
            let at = if squares.centred { Pos::new(k.x * TILE + bk.w * TILE / 2, k.y * TILE + bk.h * TILE / 2) } else { Pos::tile_center(k.x, k.y) };
            raise(&mut worth, squares.about(at, 7), 10);
        }
        // (Nobody takes a second base in the first three minutes.)
        if g.world.tick >= 180 * TICKS_PER_SECOND as u64 {
            for (x, y) in g.base_spots().into_iter().chain(g.start_tile(me)) {
                // (The middle of the main building that would go there: below
                // level 4, the middle of the tile east of that.)
                let c = if squares.centred { Pos::new((x + 2) * TILE, y * TILE + TILE * 3 / 2) } else { Pos::tile_center(x + 2, y + 1) };
                if !g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(c) < 10 * T) {
                    raise(&mut worth, squares.at(c), 6);
                }
            }
        }
        // Not what this side's buildings see anyway.
        worth.retain(|&c, _| !g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(squares.middle(c)) < 8 * T));
        worth
    }

    /// Runs the scouts of bots v2 to v4. See `Eyes`. (Bot v5's are in `tactics/eyes.rs`.)
    fn watch(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        let me = self.me;
        let sec = TICKS_PER_SECOND as u64;
        // What's in sight now.
        let (w, h) = (g.world.map.width() as i32, g.world.map.height() as i32);
        let squares = self.squares(g);
        let (across, down) = squares.count();
        for cy in 0..down {
            for cx in 0..across {
                if squares.in_sight(g, me, (cx, cy)) {
                    self.seen_at.insert((cx, cy), tick);
                }
            }
        }
        let (ex, ey) = intel.tile_of(intel.enemy_home);
        if g.visible(me, ex, ey) {
            self.looked_at = Some(tick);
        }
        // A side that sends its own keeps one out all the time: a worker to
        // begin with, the fastest fighter once there are a few. With a proper
        // army, two.
        // (Not while the base is under an attack that takes the whole army. And
        // nobody who's hurt.)
        let fit = |id: u32, kind: usize| g.fighter(id).is_none_or(|f| f.hp * 10 >= g.max_hp(kind) * 7);
        let mine: i64 = g.world.units.iter().filter(|u| u.owner == me && self.kinds[u.kind].fighter).map(|u| intel.unit_power(g, u.id)).sum();
        if self.sends_scouts() && tick >= self.next_scout && self.army_threat(intel).is_none_or(|t| t.1 * 2 < mine) {
            let fighters: Vec<(u32, i64)> = g
                .world
                .units
                .iter()
                .filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].fighter && self.kinds[u.kind].mobile && !self.scouts.contains_key(&u.id) && fit(u.id, u.kind))
                .map(|u| (u.id, g.world.kinds[u.kind].speed as i64))
                .collect();
            let fastest = fighters.iter().max_by_key(|f| (f.1, std::cmp::Reverse(f.0))).map(|f| f.0);
            // A worker that's been scouting goes back to work when a fighter can.
            let relieve = self.scouts.keys().copied().find(|&id| fighters.len() >= 6 && g.world.unit(id).is_some_and(|u| self.kinds[u.kind].worker));
            let wanted = jobs::scouts_wanted(fighters.len());
            let pick = if !self.scouting {
                // A human player's side before `tactics4`: a fighter, as
                // long as one stays.
                if self.scouts.len() < wanted && fighters.len() >= 2 { fastest } else { None }
            } else if self.scouts.len() < wanted || relieve.is_some() {
                if fighters.len() >= 6 {
                    fastest
                } else if self.scouts.is_empty() && tick >= self.workers_wait {
                    g.world
                        .units
                        .iter()
                        .filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].worker && g.jobs.contains_key(&u.id) && matches!(g.tasks.get(&u.id), Some(Task::Gather { .. })) && fit(u.id, u.kind))
                        .min_by_key(|u| (u.pos.dist(intel.enemy_home), u.id))
                        .map(|u| u.id)
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(id) = pick {
                if let Some(old) = relieve {
                    self.scouts.remove(&old);
                    self.eyes.remove(&old);
                    order_to(g, (self.level, self.home), &[old], intel.home, false);
                    self.returning.insert(old);
                }
                if self.make_scout(g, intel, id).is_ok() {
                    self.own_scouts.insert(id);
                }
            }
            self.next_scout = tick + 5 * sec;
        }
        self.blocked.retain(|_, until| tick < *until);
        let worth_seeing = if self.scouts.is_empty() { BTreeMap::new() } else { self.worth_seeing(g, intel) };
        let ids: Vec<u32> = self.scouts.keys().copied().collect();
        for id in ids {
            let Some((pos, kind, moving, flies)) = g.world.unit(id).map(|u| (u.pos, u.kind, u.is_moving(), g.combat_kinds[u.kind].flies)) else {
                // Lost: another goes out before long.
                self.scouts.remove(&id);
                self.eyes.remove(&id);
                self.own_scouts.remove(&id);
                self.scouts_lost += 1;
                self.next_scout = self.next_scout.max(tick + (10 + self.rng.below(10)) * sec);
                continue;
            };
            // Given work again by an order (a job from the player, a building
            // to put up): the order stands. It's a scout no longer, and no
            // other worker is sent for a minute and a half. (Left as a scout,
            // its next move order would have taken it off that work again.)
            if g.tasks.contains_key(&id) {
                self.scouts.remove(&id);
                self.eyes.remove(&id);
                self.own_scouts.remove(&id);
                self.workers_wait = tick + RECALLED * sec;
                continue;
            }
            let mut e = self.eyes.remove(&id).unwrap_or(Eyes { target: None, since: tick, shy_until: 0, hp: g.max_hp(kind) });
            let hp = g.fighter(id).map_or(0, |f| f.hp);
            // Badly hurt, one this side sent itself goes back, and another
            // takes over. (One the player sent stays out: it's theirs to spend.)
            if self.own_scouts.contains(&id) && hp * 10 < g.max_hp(kind) * 4 {
                self.scouts.remove(&id);
                self.own_scouts.remove(&id);
                self.next_scout = self.next_scout.max(tick + 5 * sec);
                order_to(g, (self.level, self.home), &[id], intel.home, false);
                if !self.kinds[kind].fighter {
                    self.returning.insert(id);
                }
                continue;
            }
            // What could hit it, and from how far: enemy units in sight or seen
            // in the last twenty seconds, and the enemy's buildings that shoot,
            // as far as they're known. One that could catch it is kept well
            // clear of.
            let speed = g.world.kinds[kind].speed;
            let hits = |a: &autorts_sim::combat::AttackRules| if flies { a.targets != Targets::Ground } else { a.targets != Targets::Air };
            let reach = |k: usize| -> Option<i64> {
                let r = g.combat_kinds[k].attacks.iter().filter(|a| hits(a)).map(|a| a.range).max()?;
                let faster = g.world.kinds[k].speed as i64 * 20 > speed as i64 * 19;
                Some(r + 3 * T + if faster { 4 * T } else { 0 })
            };
            let mut dangers: Vec<(Pos, i64)> = Vec::new();
            for s in &intel.seen {
                if let Some(r) = reach(s.kind) {
                    dangers.push((s.pos, r));
                }
            }
            for m in intel.roster() {
                if m.placed
                    && m.tick + 20 * sec >= tick
                    && !intel.seen.iter().any(|s| s.id == m.id)
                    && let Some(r) = reach(m.kind)
                {
                    dangers.push((m.pos, r));
                }
            }
            for k in intel.known.values() {
                if let Some(r) = g.building_combat[k.kind].attacks.iter().filter(|a| hits(a)).map(|a| a.range).max() {
                    let bk = &g.building_kinds[k.kind];
                    dangers.push((Pos::new(k.x * TILE + bk.w * TILE / 2, k.y * TILE + bk.h * TILE / 2), r + 2 * T));
                }
            }
            let close: Vec<&(Pos, i64)> = dangers.iter().filter(|(at, r)| at.dist(pos) < *r).collect();
            let hurt = hp < e.hp;
            e.hp = hp;
            if !close.is_empty() || hurt {
                // Away from it (and toward home, so it isn't driven into a
                // corner), and the square it was after is left for a while.
                let from = middle_of(self.level, intel, close.iter().map(|c| c.0)).unwrap_or(intel.enemy_home);
                let d = pos.dist(from).max(1);
                let dh = pos.dist(intel.home).max(1);
                let to = Pos::new(
                    (pos.x + ((pos.x - from.x) as i64 * 5 * T / d) as i32 + ((intel.home.x - pos.x) as i64 * 4 * T / dh) as i32).clamp(TILE, w * TILE - TILE),
                    (pos.y + ((pos.y - from.y) as i64 * 5 * T / d) as i32 + ((intel.home.y - pos.y) as i64 * 4 * T / dh) as i32).clamp(TILE, h * TILE - TILE),
                );
                if tick >= e.shy_until || hurt {
                    order_to(g, (self.level, self.home), &[id], to, false);
                    e.shy_until = tick + 2 * sec;
                    e.since = tick;
                }
                if let Some(c) = e.target.take() {
                    self.blocked.insert(c, tick + 45 * sec);
                }
                self.eyes.insert(id, e);
                continue;
            }
            if tick < e.shy_until {
                self.eyes.insert(id, e);
                continue;
            }
            // Seen, or as near as it can get: on to the next.
            if let Some(c) = e.target {
                let at = squares.middle(c);
                let stuck = !moving && tick > e.since + sec;
                if self.seen_at.get(&c) == Some(&tick) || pos.dist(at) < 2 * T {
                    // (Right by it and it still isn't in sight: it's up a
                    // cliff from where the scout stands. From level 4 that
                    // counts as looked at. Before, it was the square longest
                    // unseen still, the scout was sent to it again at once,
                    // and stood under the cliff for the rest of the match.)
                    if squares.centred {
                        self.seen_at.insert(c, tick);
                    }
                    e.target = None;
                } else if stuck {
                    self.blocked.insert(c, tick + 45 * sec);
                    e.target = None;
                }
            }
            if e.target.is_none() {
                // The square longest unseen for its worth, less the way there: a
                // tile of walking against a second and a half unseen. Not one
                // another scout is after, or that's been given up on, or that
                // something known could hit it in.
                // (Of two squares as good, it was the one further east, or of two
                // in a column the one further south, whichever end of the map
                // the scout was at. From level 4 they're told apart to a finer
                // grain, so fewer are as good as each other; and of two that
                // are, it's the one nearer the enemy's first building, then
                // the one nearer the middle of the map.)
                let taken: Vec<(i32, i32)> = self.eyes.values().filter_map(|o| o.target).collect();
                let middle = Pos::new(w * TILE / 2, h * TILE / 2);
                let best = worth_seeing
                    .iter()
                    .filter(|(c, _)| !taken.contains(c) && !self.blocked.contains_key(c))
                    .map(|(&c, &value)| {
                        let at = squares.middle(c);
                        let age = self.seen_at.get(&c).map_or(240, |&t| ((tick - t) / sec).min(240)) as i64;
                        (age * value / 10 - at.dist(pos) * 3 / (2 * T), c, at, age * value * 2 * T - at.dist(pos) * 30)
                    })
                    .filter(|(score, _, at, _)| *score > 25 && !dangers.iter().any(|(d, r)| d.dist(*at) < *r))
                    .max_by_key(|&(score, c, at, fine)| if squares.centred { (fine, -at.dist(intel.enemy_home), -at.dist(middle), c) } else { (score, 0, 0, c) });
                if let Some((_, c, at, _)) = best {
                    e.target = Some(c);
                    e.since = tick;
                    // (From level 4 it's sent to the nearest of the tiles at
                    // the square's middle that it can stand on. Sent to the
                    // middle itself, a point where four tiles meet, it was
                    // sent to the south-east one of them at either end of the
                    // map; and where that one is a cliff, the game sends a
                    // unit to the open tile nearest it, looking east first:
                    // up onto the high ground at one base, and out of the
                    // other to the foot of its cliff.)
                    let to = if squares.centred {
                        let layer = &g.world.layers[g.world.kinds[kind].layer];
                        let open = squares.middle_tiles(c).into_iter().filter(|&(x, y)| layer.open(x, y)).map(|(x, y)| Pos::tile_center(x, y));
                        open.min_by_key(|p| (p.dist(pos), p.dist(intel.enemy_home), p.dist(middle))).unwrap_or(at)
                    } else {
                        at
                    };
                    order_to(g, (self.level, self.home), &[id], to, false);
                }
            }
            if e.target.is_none() && !moving {
                // Nothing's gone stale: watch the enemy's base from the way in,
                // as near as is safe. What's made there is seen as it comes
                // out, and so is an army setting off.
                // (From level 4 that's the enemy's own way out, as its bot
                // measures it: where a main has two ways out as long as each
                // other, it needn't be the way this side goes in.)
                let way: Vec<(i32, i32)> = if self.measures_alike() { self.paths4.1.iter().skip(5).copied().collect() } else { self.path.iter().rev().skip(5).copied().collect() };
                let post = way.into_iter().map(|(x, y)| Pos::tile_center(x, y)).find(|p| !dangers.iter().any(|(d, r)| d.dist(*p) < *r + 2 * T)).unwrap_or(intel.home);
                if pos.dist(post) > 2 * T {
                    order_to(g, (self.level, self.home), &[id], post, false);
                    e.since = tick;
                }
            }
            self.eyes.insert(id, e);
        }
        // Workers that were scouts go back to work once they're home.
        let home: Vec<u32> = self.returning.iter().copied().filter(|&id| g.world.unit(id).is_none_or(|u| u.pos.dist(intel.home) < 10 * T || !u.is_moving())).collect();
        for id in home {
            self.returning.remove(&id);
            g.resume_work(id);
        }
    }

    /// Whether a unit could be made a scout now, and if not, why not.
    pub fn can_scout(&self, g: &Game, id: u32) -> Result<(), &'static str> {
        let Some(u) = g.world.unit(id) else { return Err("NO SUCH UNIT") };
        if u.owner != self.me {
            return Err("NOT YOURS");
        }
        // (From level 5 one that this side sent itself can be the player's from now on.)
        if self.scouts.contains_key(&id) && !(self.own5() && self.own_scouts.contains(&id)) {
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

    /// Whether a unit is out scouting, or (from level 5) standing watch.
    pub fn is_scout(&self, id: u32) -> bool {
        if self.own5() { matches!(self.jobs.of(id), Some(Job::Scout | Job::Watch)) } else { self.scouts.contains_key(&id) }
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
        if self.scouts.contains_key(&id) {
            's'
        } else if self.stuck.contains(&id) {
            'x'
        } else if self.army.contains(&id) {
            'a'
        } else {
            'r'
        }
    }

    /// Where the scouts are and what each is going to look at, for working
    /// on them.
    pub fn describe_scouts(&self, g: &Game) -> String {
        if self.own5() {
            return self.describe_eyes(g);
        }
        self.scouts
            .keys()
            .filter_map(|id| {
                let u = g.world.unit(*id)?;
                let e = self.eyes.get(id);
                Some(format!("{}{:?} to {:?}{}", &g.world.kinds[u.kind].id[..2], u.pos.tile(), e.and_then(|e| e.target).map(|c| self.squares(g).middle(c).tile()), if e.is_some_and(|e| g.world.tick < e.shy_until) { " shy" } else { "" }))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Runs the scouts. With `scouting` on, it also sends one now and then by
    /// itself: a fast fighter if there are a few, otherwise a worker.
    fn scout(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        if self.level >= 2 {
            return self.watch(g, intel, tick);
        }
        let me = self.me;
        if self.scouting && self.scouts.is_empty() && tick >= self.next_scout && self.mode != Mode::Attack {
            let fighters: Vec<&autorts_sim::world::Unit> = g.world.units.iter().filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].fighter && self.kinds[u.kind].mobile).collect();
            let pick = if fighters.len() >= 6 {
                fighters.iter().max_by_key(|u| (g.world.kinds[u.kind].speed, u.id)).map(|u| u.id)
            } else {
                g.world
                    .units
                    .iter()
                    .filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].worker && g.jobs.contains_key(&u.id) && matches!(g.tasks.get(&u.id), Some(Task::Gather { .. })))
                    .min_by_key(|u| (u.pos.dist(intel.enemy_home), u.id))
                    .map(|u| u.id)
            };
            if let Some(id) = pick {
                let _ = self.make_scout(g, intel, id);
            }
            return;
        }
        // Once a scout is there it runs a lap around the enemy's first building,
        // since it can't see far: only then has it had a proper look.
        // (From level 4 the lap goes round as this side reads the map: the
        // image of the other side's lap, begun on the twin of where that begins.)
        let (sx, sy) = if intel.alike { intel.frame.signs() } else { (1, 1) };
        let lap = [(5 * sx, 0), (0, 5 * sy), (-5 * sx, 0), (0, -5 * sy)];
        let (hx, hy) = intel.tile_of(intel.enemy_home);
        for (id, (leg, since)) in self.scouts.clone() {
            let again = tick + (80 + self.rng.below(40)) * TICKS_PER_SECOND as u64;
            let Some((pos, kind, moving)) = g.world.unit(id).map(|u| (u.pos, u.kind, u.is_moving())) else {
                self.scouts.remove(&id);
                self.next_scout = again;
                continue;
            };
            let hp = g.fighter(id).map_or(0, |f| f.hp);
            let goal = match leg {
                0 => intel.enemy_home,
                n => Pos::tile_center(hx + lap[n as usize - 1].0, hy + lap[n as usize - 1].1),
            };
            let hurt = hp * 10 < g.max_hp(kind) * 5;
            let arrived = pos.dist(goal) < if leg == 0 { 5 * T } else { 2 * T };
            // Stopped short: it can't get any nearer. (Not just setting off.)
            let stuck = !moving && tick > since + TICKS_PER_SECOND as u64;
            if (arrived || stuck) && !hurt && leg < 4 {
                if leg + 1 >= 3 {
                    self.looked_at = Some(tick);
                }
                let (dx, dy) = lap[leg as usize];
                order_to(g, (self.level, self.home), &[id], Pos::tile_center(hx + dx, hy + dy), false);
                self.scouts.insert(id, (leg + 1, tick));
            } else if arrived || hurt || stuck {
                if arrived {
                    self.looked_at = Some(tick);
                }
                self.scouts.remove(&id);
                self.next_scout = again;
                // Fighters go back to the army by themselves; the rest go home.
                if !self.kinds[kind].fighter {
                    order_to(g, (self.level, self.home), &[id], intel.home, false);
                    self.returning.insert(id);
                }
            }
        }
        // Workers that were scouts go back to work once they're home.
        let home: Vec<u32> = self.returning.iter().copied().filter(|&id| g.world.unit(id).is_none_or(|u| u.pos.dist(intel.home) < 10 * T || !u.is_moving())).collect();
        for id in home {
            self.returning.remove(&id);
            g.resume_work(id);
        }
    }

    /// Units with no attack. Healers and casters follow the army's middle; a
    /// detector goes too once the enemy has shown invisibility; the rest stay home.
    fn support(&mut self, g: &mut Game, intel: &Intel, anchor: Pos, rally: Pos) {
        let me = self.me;
        let with_army = if self.mode == Mode::Gather { self.army_threat(intel).map_or(rally, |t| t.0) } else { anchor };
        let spot = behind(intel, with_army, self.objective);
        crate::trace::say(|| {
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            let read = |p: Pos| intel.frame.as_read(p, w, h);
            format!("player {me}'s support: with {:?}, headed {:?}, to stand at {:?}", read(with_army), read(self.objective), read(spot))
        });
        let mut followers: Vec<u32> = g.world.units.iter().filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].support && self.kinds[u.kind].mobile && !self.is_scout(u.id)).map(|u| u.id).collect();
        if self.own5() {
            // (Which of them it is, fighter or not, has been settled: `choose_what_detects`.)
            self.follow_the_army(g, spot);
        } else if intel.seen_invisible && self.mode == Mode::Attack {
            let has = followers.iter().any(|&id| self.kinds[g.world.unit(id).unwrap().kind].detects);
            if !has
                && let Some(d) = g
                    .world
                    .units
                    .iter()
                    .filter(|u| u.owner == me && self.kinds[u.kind].detects && self.kinds[u.kind].mobile && !self.kinds[u.kind].fighter && !self.kinds[u.kind].worker)
                    .min_by_key(|u| u.pos.dist(anchor))
            {
                followers.push(d.id);
            }
        }
        let go: Vec<u32> = followers
            .into_iter()
            .filter(|&id| {
                let (u, f) = (g.world.unit(id).unwrap(), g.fighter(id).unwrap());
                !matches!(f.order, Order::Cast { .. }) && f.healing.is_none() && u.pos.dist(spot) > 3 * T && !matches!(&f.order, Order::AttackMove(p) if *p == spot)
            })
            .collect();
        if !go.is_empty() {
            order_to(g, (self.level, self.home), &go, spot, true);
        }
    }

    /// Workers near a threat fight if that would win it, flee to another base if
    /// there is one, and otherwise fight anyway. They go back to work afterwards.
    /// (From level 5 whether they'd win against what the army's answering is tried, and if
    /// they wouldn't they don't fight: `workers_tried`.)
    ///
    /// `others` are the places of the other threats they're told of in the same second (from
    /// level 5): whoever's nearer one of those isn't counted here or sent here, and nobody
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
        let tried = self.own5() && self.parties.workers.first().is_some_and(|w| w.0 == at);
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
                order_to(g, (self.level, self.home), &ids, at, true);
                self.fighting_workers.extend(ids);
            }
        } else if let Some(safe) = elsewhere {
            let ids: Vec<u32> = near.iter().map(|n| n.1).filter(|id| !self.fleeing_workers.contains(id) && !self.fighting_workers.contains(id)).collect();
            if !ids.is_empty() {
                order_to(g, (self.level, self.home), &ids, safe, false);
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
            order_to(g, (self.level, self.home), &idle, at, true);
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
        let near = Near::new(g, &intel.seen, intel.alike);
        let retreating = matches!(self.mode, Mode::Retreat(_));
        // Health each enemy has left after the shots already promised this round.
        let mut left: Vec<i64> = intel.seen.iter().map(|s| s.hp).collect();
        // From level 3: and after this side's attacks already under way, swings and
        // shots in the air, since hits land when the art says (2026-12-10) and a unit
        // that picks a target already doomed wastes its attack.
        if self.level >= 3 {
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
        }
        if self.level >= 5 {
            // Nor is what's dying of poison already worth another shot.
            for (i, s) in intel.seen.iter().enumerate() {
                if let Some(f) = g.fighter(s.id) {
                    left[i] -= f.poisons.iter().filter(|p| p.2).map(|p| p.0 * (p.1 as i64).min(48)).sum::<i64>();
                }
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
        let mut claimed: BTreeSet<u32> = BTreeSet::new();
        // From level 4: and what this side is already casting at, since a cast takes
        // effect at its animation's frame (2026-12-20): before, the next round's casters
        // picked the same target again.
        if self.level >= 4 {
            for (id, f) in &g.fighters {
                if let Some(c) = &f.casting
                    && let CastTarget::Unit(t) = c.target
                    && g.world.unit(*id).is_some_and(|u| u.owner == me)
                {
                    claimed.insert(t);
                }
            }
        }
        // From level 5, spells go by what they'd come to (`casting`), and a caster still
        // walking up to its target counts too.
        let mut underway = Vec::new();
        if self.level >= 5 {
            underway = self.underway(g);
            self.feel(g, &mine);
            self.sent.retain(|id, (a, t)| g.fighter(*id).is_some_and(|f| matches!(f.order, Order::Cast { ability, target } if (ability, target) == (*a, *t))));
            self.stalled.retain(|id, _| g.world.unit(*id).is_some());
            self.given_up.retain(|_, x| x.1 > tick);
        }
        let mut reaches = reach::Reaches::default();

        for m in &mine {
            let info = self.kinds[m.kind].clone();
            let Some(f) = g.fighter(m.id).cloned() else { continue };
            // (From level 4: nor one casting, which does nothing else till it's cast.)
            // One on its way to cast is left to it, though from level 5 it thinks again on the
            // way if it was sent from here, and not by the player whose units these are.
            let walking = self.sent.get(&m.id).copied();
            if f.morph.is_some() || f.locked > 0 || (matches!(f.order, Order::Cast { .. }) && walking.is_none()) || (self.level >= 4 && f.casting.is_some()) {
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
            // A raider keeps going until it's there, and comes back without stopping. (From
            // level 5, but for seeing off somebody weak who's upon it.)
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
            if self.level >= 5 {
                if self.cast_best(g, intel, m, &near, &mine, &left, &mut underway, retreating, walking) || info.support {
                    continue;
                }
            } else if (info.support || g.combat_kinds[m.kind].abilities.iter().any(|a| (a.rules.mana() > 0 && a.rules.range().is_some()) || matches!(a.rules, AbilityRules::Buff { .. })))
                && (self.cast_spells(g, intel, m, &near, &mut claimed, tick) || info.support)
            {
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
                order_to(g, (self.level, self.home), &[m.id], self.goal(m.id), true);
            }
            // Mending (from level 3): a hurt unit that heals fast by itself stays
            // out of reach until it's most of the way back.
            if self.mending.contains(&m.id) {
                if m.hp * 100 >= max_hp * MEND_UNTIL {
                    self.mending.remove(&m.id);
                    order_to(g, (self.level, self.home), &[m.id], self.goal(m.id), true);
                } else {
                    let foes = near.within(m.pos, 8 * T);
                    if let Some(foe) = foes.iter().map(|&i| intel.seen[i].pos).min_by_key(|p| p.dist(m.pos)) {
                        let d = foe.dist(m.pos).max(1);
                        let away = Pos::new(m.pos.x + ((m.pos.x - foe.x) as i64 * 5 * T / d) as i32, m.pos.y + ((m.pos.y - foe.y) as i64 * 5 * T / d) as i32);
                        order_to(g, (self.level, self.home), &[m.id], away, false);
                    } else if !matches!(f.order, Order::Idle) {
                        g.order_stop_units(&[m.id]);
                    }
                    continue;
                }
            }
            if retreating && self.army.contains(&m.id) {
                continue;
            }

            // From level 5, one that's after something it can't get at strikes something else
            // (`reach`). (Not a raider: a raid's after workers, and goes home when it can't get
            // at any.)
            let turns = self.level >= 5 && self.focus && info.mobile && !info.worker && raider.is_none();
            // Attacks that cost something: on while they're worth it. (Before what's near is
            // looked at: with nobody near, only buildings to strike, they never are.)
            if self.level >= 5 {
                self.pays(g, intel, m, &near, &mine, &left, max_hp);
            }
            let close = near.within(m.pos, reach + 4 * T);
            if close.is_empty() {
                if turns {
                    self.strikes_instead(g, intel, m, &f, &near, &visible_buildings, &mut reaches);
                }
                continue;
            }
            let nearest = close.iter().map(|&i| intel.seen[i].pos.dist(m.pos) - m.radius).min().unwrap_or(i64::MAX);

            if self.level < 5 {
                self.spend(g, m, max_hp);
            }

            // Boosts: when there's something in range to use them on. (From level 5 they're
            // weighed with its spells, above.)
            if self.level < 5
                && nearest <= info.range + 2 * T
                && f.stim.is_none()
                && f.hp * 10 >= max_hp * 6
                && let Some(ai) = g.combat_kinds[m.kind].ability_where(|r| matches!(r, AbilityRules::Stim { .. }))
                && g.can_use(m.id, ai)
            {
                let name = g.combat_kinds[m.kind].abilities[ai].name.clone();
                let _ = g.cast(m.id, &name, CastTarget::Myself);
            }
            // Invisibility: to close in unseen, when the enemy is near but out of range.
            if nearest > info.range + T && nearest < 9 * T && !info.worker && self.mode != Mode::Gather {
                self.hide(g, m.id);
            }

            // From level 3: badly hurt, and it mends fast by itself: out of the
            // fight to mend, if others are there to carry on.
            if self.level >= 3 && raider.is_none() && info.mobile && !info.worker && m.hp * 100 < max_hp * MEND_BELOW && Tactics::mends(g, m.kind) {
                let friends = mine.iter().filter(|o| o.id != m.id && self.kinds[o.kind].fighter && !self.mending.contains(&o.id) && o.pos.dist(m.pos) < 6 * T).count();
                if friends >= MEND_COVER {
                    self.mending.insert(m.id);
                    let foe = close.iter().map(|&i| intel.seen[i].pos).min_by_key(|p| p.dist(m.pos)).unwrap();
                    let d = foe.dist(m.pos).max(1);
                    let away = Pos::new(m.pos.x + ((m.pos.x - foe.x) as i64 * 5 * T / d) as i32, m.pos.y + ((m.pos.y - foe.y) as i64 * 5 * T / d) as i32);
                    order_to(g, (self.level, self.home), &[m.id], away, false);
                    continue;
                }
            }

            // Stepping back when badly hurt, if others are there to carry on.
            let ranged = info.range >= 2 * T;
            // (From level 5, only with mana its spells don't want: blinking whenever it could
            // was worth nothing in even fights, 2026-12-22.)
            let blinks = Self::blink(g, m).filter(|_| self.level < 5 || Self::mana_to_blink(g, m));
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
                    order_to(g, (self.level, self.home), &[m.id], away, false);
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

            // Backing away between shots, from enemies that are slower and can't
            // reach as far: fire, step back while the weapon readies, fire again.
            let was_kiting = self.kiting.remove(&m.id);
            if self.kite && ranged && info.mobile && !f.cooldowns.is_empty() {
                let cd = f.cooldowns.iter().copied().min().unwrap_or(0) as u64;
                let my_speed = g.combat_kinds[m.kind].speed * g.world.unit(m.id).map_or(100, |u| u.speed_percent) as f64;
                let chaser = close
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| {
                        let k = &self.kinds[s.kind];
                        let their_speed = g.combat_kinds[s.kind].speed * g.world.unit(s.id).map_or(100, |u| u.speed_percent) as f64;
                        let gap = s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64;
                        // (From level 3, however fast it is: it has to stop
                        // to hit, so it gets fewer blows in at what keeps
                        // stepping away, and closes only while this unit
                        // stands to fire.)
                        let slower = self.level >= 3 || their_speed * 1.1 <= my_speed;
                        intel.power[s.kind] > 0 && k.range + T < info.range && slower && gap <= k.range + 2 * T
                    })
                    .min_by_key(|s| s.pos.dist(m.pos));
                // (From level 3 it's the weapon that can hit the chaser that has
                // to be readying: a unit with one for the ground and one for
                // the air always has one of them ready.)
                let cd = match chaser {
                    Some(s) if self.level >= 3 => g.combat_kinds[m.kind].attacks.iter().zip(&f.cooldowns).filter(|(a, _)| a.hits(s.flies)).map(|(_, c)| *c as u64).min().unwrap_or(0),
                    _ => cd,
                };
                // From level 4: time to step back is what's left once its attack has
                // struck, since it stands still till then (2026-12-20).
                let wait = if self.level >= 4 { f.swings.iter().map(|s| s.at).max().map_or(0, |at| at.saturating_sub(tick)) } else { 0 };
                if cd > wait + MICRO_EVERY + 2
                    && let Some(s) = chaser
                {
                    let d = s.pos.dist(m.pos).max(1);
                    let away = Pos::new(m.pos.x + ((m.pos.x - s.pos.x) as i64 * 3 * T / d) as i32, m.pos.y + ((m.pos.y - s.pos.y) as i64 * 3 * T / d) as i32);
                    // From level 5, one that jumps cliffs doesn't step back over one: its
                    // weapon's ready again long before it's over and back.
                    let layer = &g.world.layers[g.world.kinds[m.kind].layer];
                    if self.level < 5 || layer.hops().is_empty() || layer.line_open(m.pos, away) {
                        order_to(g, (self.level, self.home), &[m.id], away, false);
                        self.kiting.insert(m.id);
                        continue;
                    }
                }
            }

            if !self.focus || g.combat_kinds[m.kind].attacks.is_empty() {
                if was_kiting {
                    order_to(g, (self.level, self.home), &[m.id], self.goal(m.id), true);
                }
                continue;
            }
            // From level 5, a healer that fights mends whoever's in its reach between its
            // blows. (In even fights with a healer in them it left this side 6 points more of
            // its army than the other: 2026-12-22.)
            if self.level >= 5 && self.mends_between_blows(g, m, &mine) {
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
            // From level 5, one that fights hand to hand strikes something in its reach if
            // its blow's ready, and gives up for a while on what it can't get any nearer to.
            let hand_to_hand = self.level >= 5 && !ranged;
            let given_up = if hand_to_hand { self.gives_up(g, m, &f, info.range, tick) } else { None };
            let in_reach = |i: usize| {
                let s = &intel.seen[i];
                let gap = s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64;
                left[i] > 0 && attacks.iter().any(|a| (if s.flies { a.5 } else { a.4 }) && gap <= a.0 && gap >= a.1)
            };
            let ready = hand_to_hand && f.cooldowns.iter().any(|c| *c as u64 <= MICRO_EVERY) && close.iter().any(|&i| in_reach(i));
            for &i in &close {
                let s = &intel.seen[i];
                if left[i] <= 0 || (workers_only && g.units[s.kind].gather.is_empty()) || ((ready || given_up == Some(s.id)) && !in_reach(i)) {
                    continue;
                }
                if self.level >= 5 && !in_reach(i) && !reaches.gets_at(g, me, m, Target::Unit(s.id)) {
                    continue;
                }
                let gap = (s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64).max(0);
                // The damage one hit of the best attack that fits would do.
                let Some(u) = g.world.unit(s.id) else { continue };
                let def = g.unit_defenses(s.id, u.owner, s.kind);
                let slack = if ranged { T } else { 5 * T };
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
                    let mut sc = (intel.power[s.kind].max(20)) * 1_000_000 / left[i].max(1);
                    // From level 5, one whose shots burst counts what else is in the burst.
                    if self.level >= 5 && info.blast > 0 {
                        for j in near.within(s.pos, info.blast + 3 * T / 2) {
                            let o = &intel.seen[j];
                            if j != i && left[j] > 0 && o.flies == s.flies && o.pos.dist(s.pos) - g.world.kinds[o.kind].radius as i64 <= info.blast {
                                sc += intel.power[o.kind].max(20) * 1_000_000 / left[j].max(1) * 2 / 3;
                            }
                        }
                    }
                    // From level 3, what this unit's hits do to it counts: the
                    // quickest to bring down for its danger, defenses and all.
                    if self.level >= 3 {
                        sc = sc * dmg / undefended.max(1);
                    }
                    if current == Some(s.id) {
                        sc = sc * 12 / 10;
                    }
                    if left[i] <= dmg {
                        sc = sc * 15 / 10;
                    }
                    // Anything in range now comes far ahead of anything that isn't.
                    if gap > attacks.iter().map(|a| a.0).max().unwrap_or(0) {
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
                    // (From level 5, of those about as near the one worth the more for its
                    // health.)
                    if self.level >= 5 {
                        sc = sc * self.kinds[s.kind].dense.clamp(300, 1200).isqrt() / 24;
                    }
                    if self.level >= 3 {
                        sc = sc * dmg / undefended.max(1);
                    }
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
                // finished it (with those under way, above, from level 3).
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
                order_to(g, (self.level, self.home), &[m.id], self.goal(m.id), true);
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

    /// Switches a unit's attacks that cost something on or off: they're paid for with the
    /// mana its spells don't need, and with health only while it has some to spare.
    fn spend(&mut self, g: &mut Game, m: &Me, max_hp: i64) {
        let ck = &g.combat_kinds[m.kind];
        let Some(f) = g.fighter(m.id) else { return };
        let keep = ck.abilities.iter().map(|a| a.rules.mana()).max().unwrap_or(0);
        let mut turn: Vec<(usize, bool)> = Vec::new();
        for (ai, a) in ck.abilities.iter().enumerate() {
            if let AbilityRules::EnhancedAttack { mana, health, .. } = a.rules
                && a.rules.switches()
            {
                let on = f.switched_off & (1 << ai) == 0;
                let spare = mana == 0 || f.mana >= keep + mana;
                let healthy = health == 0 || m.hp * 100 >= max_hp * if on { 25 } else { 35 };
                if on != (spare && healthy) {
                    turn.push((ai, !on));
                }
            }
        }
        for (ai, on) in turn {
            g.switch(m.id, ai, on);
        }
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

    /// Switches a unit to the form that can't move, if there's something for that
    /// form to shoot and nothing too close. Returns whether it did.
    fn deploy(&mut self, g: &mut Game, intel: &Intel, m: &Me, form: usize, near: &Near, buildings: &[(u32, Pos)]) -> bool {
        let fk = &g.combat_kinds[form];
        let range = fk.attacks.iter().map(|a| a.range).max().unwrap_or(0);
        let min = fk.attacks.iter().map(|a| a.min_range).max().unwrap_or(0);
        let hits = |flies: bool| fk.attacks.iter().any(|a| a.hits(flies));
        let foes = near.within(m.pos, range + 2 * T);
        let in_band = foes.iter().any(|&i| {
            let s = &intel.seen[i];
            let d = s.pos.dist(m.pos) - m.radius;
            hits(s.flies) && d <= range - T && d >= min + T / 2
        }) || (hits(false) && self.mode == Mode::Attack && buildings.iter().any(|(_, c)| c.dist(m.pos) <= range - T / 2));
        let too_close = foes.iter().filter(|&&i| intel.seen[i].pos.dist(m.pos) - m.radius < min + T).count();
        let can_fight_here = !g.combat_kinds[m.kind].attacks.is_empty();
        if !in_band || (too_close > 0 && can_fight_here) {
            return false;
        }
        let id = g.world.kinds[form].id.clone();
        if g.transform(m.id, &id).is_ok() {
            self.last_busy.insert(m.id, g.world.tick);
            return true;
        }
        false
    }

    /// Switches a deployed unit back to the form that moves, once it's had nothing
    /// to shoot for a few seconds.
    #[allow(clippy::too_many_arguments)]
    fn pack(&mut self, g: &mut Game, intel: &Intel, m: &Me, form: usize, near: &Near, buildings: &[(u32, Pos)], tick: u64) {
        let ck = &g.combat_kinds[m.kind];
        let range = ck.attacks.iter().map(|a| a.range).max().unwrap_or(0);
        let hits = |flies: bool| ck.attacks.iter().any(|a| a.hits(flies));
        let busy = near.within(m.pos, range + 2 * T).iter().any(|&i| hits(intel.seen[i].flies))
            || (hits(false) && self.mode == Mode::Attack && buildings.iter().any(|(_, c)| c.dist(m.pos) <= range + T));
        if busy {
            self.last_busy.insert(m.id, tick);
            return;
        }
        let since = *self.last_busy.entry(m.id).or_insert(tick);
        let leaving = matches!(self.mode, Mode::Retreat(_)) && self.army.contains(&m.id);
        if tick >= since + 4 * TICKS_PER_SECOND as u64 || leaving {
            let id = g.world.kinds[form].id.clone();
            if g.transform(m.id, &id).is_ok() {
                self.last_busy.remove(&m.id);
            }
        }
    }

    /// Uses a caster's spells where they're worth their mana. One spell a round.
    fn cast_spells(&mut self, g: &mut Game, intel: &Intel, m: &Me, near: &Near, claimed: &mut BTreeSet<u32>, tick: u64) -> bool {
        let me = self.me;
        let abilities: Vec<(usize, String, AbilityRules)> = g.combat_kinds[m.kind].abilities.iter().enumerate().map(|(i, a)| (i, a.name.clone(), a.rules.clone())).collect();
        for (ai, name, rules) in abilities {
            let Some(range) = rules.range().or(rules.on_its_caster().then_some(0)) else { continue };
            if matches!(rules, AbilityRules::Heal { .. } | AbilityRules::Blink { .. }) || !g.can_use(m.id, ai) {
                continue;
            }
            // Enemies it could walk a little way to reach.
            let foes: Vec<usize> = near.within(m.pos, range + m.radius + 4 * T);
            let cloud_free = |c: Pos, r: i64, clouds: &[(Pos, i64, u64)]| !clouds.iter().any(|(p, pr, _)| p.dist(c) < (r + pr) * 2 / 3);
            let mut cloud = None;
            let target = match &rules {
                AbilityRules::Lockdown { condition, .. } => foes
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| !claimed.contains(&s.id) && intel.power[s.kind] >= 500 && g.lockdown_fits(s.id, *condition) && g.fighter(s.id).is_some_and(|f| f.locked == 0))
                    .max_by_key(|s| (s.power, s.id))
                    .map(|s| (CastTarget::Unit(s.id), Some(s.id))),
                AbilityRules::Matrix { .. } => {
                    // A strong friend that's hurt and in the fight.
                    g.world
                        .units
                        .iter()
                        .filter(|u| u.owner == me && !u.hidden && u.id != m.id && u.pos.dist(m.pos) < range + 4 * T && intel.power[u.kind] >= 300 && !claimed.contains(&u.id))
                        .filter(|u| g.fighter(u.id).is_some_and(|f| f.matrix.is_none() && f.hp * 4 < g.max_hp(u.kind) * 3) && !near.within(u.pos, 6 * T).is_empty())
                        .max_by_key(|u| (intel.power[u.kind], u.id))
                        .map(|u| (CastTarget::Unit(u.id), Some(u.id)))
                }
                AbilityRules::Emp { radius, .. } => {
                    // Where the most enemy mana is.
                    let mana = |c: Pos| -> i64 { near.within(c, *radius).iter().map(|&i| g.fighter(intel.seen[i].id).map_or(0, |f| f.mana)).sum() };
                    foes.iter().map(|&i| &intel.seen[i]).map(|s| (mana(s.pos), s)).filter(|(v, _)| *v >= 150_000).max_by_key(|(v, s)| (*v, s.id)).map(|(_, s)| (CastTarget::Unit(s.id), None))
                }
                AbilityRules::PoisonCloud { radius, per_tick, ticks, .. } => {
                    let total = per_tick * *ticks as i64;
                    let worth = |c: Pos| -> i64 { near.within(c, *radius).iter().map(|&i| intel.seen[i].hp.min(total)).sum() };
                    foes.iter()
                        .map(|&i| &intel.seen[i])
                        .filter(|s| cloud_free(s.pos, *radius, &self.clouds))
                        .map(|s| (worth(s.pos), s))
                        .filter(|(v, _)| *v >= 240_000.min(total * 9 / 10))
                        .max_by_key(|(v, s)| (*v, s.id))
                        .map(|(_, s)| {
                            cloud = Some((s.pos, *radius, tick + *ticks as u64 / 2));
                            (CastTarget::Unit(s.id), None)
                        })
                }
                AbilityRules::SlowCloud { radius, ticks, .. } => {
                    let worth = |c: Pos| -> i64 { near.within(c, *radius).iter().map(|&i| intel.seen[i].power).sum() };
                    foes.iter()
                        .map(|&i| &intel.seen[i])
                        .filter(|s| cloud_free(s.pos, *radius, &self.clouds))
                        .map(|s| (worth(s.pos), s))
                        .filter(|(v, _)| *v >= 1200)
                        .max_by_key(|(v, s)| (*v, s.id))
                        .map(|(_, s)| {
                            cloud = Some((s.pos, *radius, tick + *ticks as u64 * 2 / 3));
                            (CastTarget::Unit(s.id), None)
                        })
                }
                AbilityRules::SpellAttack { damage, kind, .. } => foes
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| !claimed.contains(&s.id))
                    .filter_map(|s| {
                        let def = g.unit_defenses(s.id, intel.enemy, s.kind)[type_index(*kind)];
                        let hit = damage * (1000 - def) / 1000;
                        // Most of the damage must count, on something worth it.
                        (s.hp * 10 >= hit * 6 && intel.power[s.kind] >= 600).then_some((s.hp.min(hit), s))
                    })
                    .max_by_key(|(v, s)| (*v, s.id))
                    .map(|(_, s)| (CastTarget::Unit(s.id), Some(s.id))),
                // The most mana it can take, nearly all it can.
                AbilityRules::ManaBurn { amount, .. } => foes
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| !claimed.contains(&s.id))
                    .filter_map(|s| {
                        let burnt = g.fighter(s.id).map_or(0, |f| f.mana).min(*amount);
                        (burnt * 10 >= amount * 6).then_some((burnt, s))
                    })
                    .max_by_key(|(v, s)| (*v, s.power, s.id))
                    .map(|(_, s)| (CastTarget::Unit(s.id), Some(s.id))),
                AbilityRules::Buff { on, radius, raises, .. } => {
                    let has = |id: u32| g.fighter(id).is_some_and(|f| f.buffs.iter().any(|b| (b.kind, b.ability) == (m.kind, ai)));
                    let own = |id: u32| g.world.unit(id).filter(|u| !has(id) && self.helps(g, near, intel, u, raises));
                    let around = |c: Pos, r: i64| g.world.units.iter().filter(|u| u.owner == me && u.pos.dist(c) <= r && own(u.id).is_some()).count();
                    // (Enough of them: three, or half of those there are about.)
                    let enough = |n: usize, c: Pos| n >= 3 || (n > 0 && n * 2 >= around(c, 8 * T));
                    match on {
                        BuffOn::Myself => own(m.id).map(|_| (CastTarget::Myself, None)),
                        // The strongest of those fighting. One that only keeps it alive goes
                        // on one that's been hurt.
                        BuffOn::Ally => {
                            let keeps = raises.damage_percent == 0 && raises.attack_percent == 0 && raises.move_percent == 0 && raises.range == 0;
                            g.world
                                .units
                                .iter()
                                .filter(|u| u.owner == me && u.pos.dist(m.pos) < range + 4 * T && !claimed.contains(&u.id) && own(u.id).is_some())
                                .filter(|u| !keeps || g.fighter(u.id).is_some_and(|f| f.hp * 10 < g.max_hp(u.kind) * 9))
                                .max_by_key(|u| (intel.power[u.kind], u.id))
                                .map(|u| (CastTarget::Unit(u.id), Some(u.id)))
                        }
                        BuffOn::Area if range == 0 => enough(around(m.pos, *radius), m.pos).then_some((CastTarget::Myself, None)),
                        BuffOn::Area => g
                            .world
                            .units
                            .iter()
                            .filter(|u| u.owner == me && u.pos.dist(m.pos) < range + 4 * T && own(u.id).is_some())
                            .map(|u| (around(u.pos, *radius), u))
                            .filter(|(n, u)| enough(*n, u.pos))
                            .max_by_key(|(n, u)| (*n, u.id))
                            .map(|(_, u)| (CastTarget::Unit(u.id), None)),
                        BuffOn::Aura => None,
                    }
                }
                AbilityRules::Deathtouch { permille, targets, .. } => foes
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| !claimed.contains(&s.id) && match targets {
                        Targets::Ground => !s.flies,
                        Targets::Air => s.flies,
                        Targets::Both => true,
                    })
                    .filter_map(|s| {
                        let def = g.unit_defenses(s.id, intel.enemy, s.kind)[2];
                        let hit = g.max_hp(s.kind) * permille / 1000 * (1000 - def) / 1000;
                        (hit >= 50_000 && s.hp * 10 >= hit * 8).then_some((hit, s))
                    })
                    .max_by_key(|(v, s)| (*v, s.id))
                    .map(|(_, s)| (CastTarget::Unit(s.id), Some(s.id))),
                _ => None,
            };
            if let Some((t, claim)) = target
                && g.cast(m.id, &name, t).is_ok()
            {
                if let Some(c) = claim {
                    claimed.insert(c);
                }
                self.clouds.extend(cloud);
                return true;
            }
        }
        false
    }
}
