//! Trying a fight out before taking it, and while it's going on.
//!
//! The strong Brood War bots decide whether to fight by simulating the fight
//! (SparCraft in UAlbertaBot, and the quicker simulators of later bots). This
//! game is cheap to run and always plays out the same way, so the bot doesn't
//! need a simplified model: it sets the fight up on an open practice field with
//! the real rules and runs it.
//!
//! What goes in is only what the side knows: its own units as they stand, the
//! enemy units it can see or remembers, and the enemy buildings that shoot. The
//! field is flat and open, so cliffs and chokes aren't in it.
//!
//! A fight to try is a `Trial`: once set up it owns everything it needs, so it
//! can be run on another thread (`ask`, `use_helpers`) while the match goes on,
//! and comes out the same wherever it's run.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use autorts_sim::fights::FieldLike;
use autorts_sim::game::Game;
use autorts_sim::terrain::{Pos, TILE};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::intel::Intel;
use crate::planner::worth;
use crate::tactics::{MICRO_EVERY, Tactics};

/// A unit in a fight to be tried.
#[derive(Clone, Copy, Debug)]
pub struct SimUnit {
    pub kind: usize,
    pub pos: Pos,
    /// Health, in thousandths.
    pub hp: i64,
}

/// A building that shoots, in a fight to be tried.
#[derive(Clone, Copy, Debug)]
pub struct SimBuilding {
    pub kind: usize,
    /// Its top-left tile.
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Side {
    pub units: Vec<SimUnit>,
    pub buildings: Vec<SimBuilding>,
}

impl Side {
    /// The middle of its buildings if it has any (that's where it makes its
    /// stand), otherwise of its units.
    fn middle(&self, g: &Game) -> Option<Pos> {
        let pts: Vec<Pos> = if self.buildings.is_empty() {
            self.units.iter().map(|u| u.pos).collect()
        } else {
            self.buildings.iter().map(|b| Pos::new(b.x * TILE + g.building_kinds[b.kind].w * TILE / 2, b.y * TILE + g.building_kinds[b.kind].h * TILE / 2)).collect()
        };
        if pts.is_empty() {
            return None;
        }
        let n = pts.len() as i64;
        Some(Pos::new((pts.iter().map(|p| p.x as i64).sum::<i64>() / n) as i32, (pts.iter().map(|p| p.y as i64).sum::<i64>() / n) as i32))
    }

    fn units_middle(&self) -> Option<Pos> {
        if self.units.is_empty() {
            return None;
        }
        let n = self.units.len() as i64;
        Some(Pos::new((self.units.iter().map(|u| u.pos.x as i64).sum::<i64>() / n) as i32, (self.units.iter().map(|u| u.pos.y as i64).sum::<i64>() / n) as i32))
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty() && self.buildings.is_empty()
    }

    /// `kept` out of every `of` of it, for a big fight to be tried smaller: that share of each
    /// kind, the hurt and the healthy alike. What doesn't come out even in one kind is made up
    /// for in the next cheaper, so that the whole is worth that share of what it was. And they
    /// stand closer together, each with as much room as before.
    ///
    /// (Of two units as hurt, the one that comes first row by row: the sides have been turned
    /// the way the fight's tried, `Trial::the_same_way_round`, so it's the same one from both
    /// ends of a map.)
    fn share(&self, g: &Game, kept: i64, of: i64) -> Side {
        // Each kind, the dearest first, and which they are.
        let mut kinds: BTreeMap<(Reverse<i64>, bool, usize), Vec<usize>> = BTreeMap::new();
        for (i, u) in self.units.iter().enumerate() {
            kinds.entry((Reverse(worth(g, u.kind).max(1) as i64), false, u.kind)).or_default().push(i);
        }
        for (i, b) in self.buildings.iter().enumerate() {
            let cost = g.building_kinds[b.kind].cost;
            kinds.entry((Reverse((cost.matter + cost.energy).max(1) as i64), true, b.kind)).or_default().push(i);
        }
        let mut stays = [vec![false; self.units.len()], vec![false; self.buildings.len()]];
        // (One of the dearest kind of unit, and of building.)
        let mut one = [None; 2];
        let mut over = 0;
        for ((Reverse(each), building, _), mut which) in kinds {
            let n = which.len() as i64;
            let due = n * each * kept + over;
            let stay = ((due + each * of / 2) / (each * of)).clamp(0, n);
            over = due - stay * each * of;
            which.sort_by_key(|&i| if building { (0, self.buildings[i].y, self.buildings[i].x) } else { (self.units[i].hp, self.units[i].pos.y, self.units[i].pos.x) });
            one[building as usize].get_or_insert(which[which.len() / 2]);
            for j in 0..stay {
                stays[building as usize][which[((2 * j + 1) * n / (2 * stay)) as usize]] = true;
            }
        }
        // Of what there's little of beside the other side, one stays all the same: a lone tower
        // that was left out left two hundred with no fight to try, and that counts as one that
        // isn't worth it.
        let which = self.units.is_empty() as usize;
        if let Some(i) = one[which]
            && !stays[which].contains(&true)
        {
            stays[which][i] = true;
        }
        let n = self.units.len() as i64;
        let (x, y) = (self.units.iter().map(|u| u.pos.x as i64).sum::<i64>(), self.units.iter().map(|u| u.pos.y as i64).sum::<i64>());
        // (In thousandths of the way to their middle.)
        let nearer = 1000 - (1_000_000 * kept / of).isqrt();
        let closer = |u: &SimUnit| SimUnit { pos: Pos::new(u.pos.x - ((u.pos.x as i64 * n - x) * nearer / (1000 * n)) as i32, u.pos.y - ((u.pos.y as i64 * n - y) * nearer / (1000 * n)) as i32), ..*u };
        let [units, buildings] = stays;
        Side {
            units: self.units.iter().zip(units).filter(|u| u.1).map(|u| closer(u.0)).collect(),
            buildings: self.buildings.iter().zip(buildings).filter(|b| b.1).map(|b| *b.0).collect(),
        }
    }
}

/// From level 5, how many units a fight's tried with at most, both sides together: a bigger one
/// is tried with a fair share of each side (`Side::share`), and what comes out is reckoned up
/// again.
///
/// Drafted armies of about the same worth, 165 pairs of 137 units on average and 195 of 246
/// (2026-12-22): how often eleven yes-or-no questions the bot puts to a tried fight (worth it at
/// 50 to 150, decisive, won, better to stay) had the same answer as with everyone in it. Tried
/// again whole with everyone standing up to half a tile elsewhere, 91.7% and 94.5%; with 120 of
/// them 94.0% and 88.9%; with 90, 89.9% and 89.0%; with 60, 88.2% and 84.8%; and as it was done
/// before, every second or third unit of each side with 46 to 90 left, 86.1% and 82.5%. (With
/// 90 standing as far apart as they did, 89.5% and 85.7%.) A fight of 246 took 151 thousandths
/// of a second, one with 90 of them 42.
const AT_MOST: usize = 90;

/// How a tried fight came out, in resources' worth: what each side brought and
/// what it lost. Damage short of killing counts in proportion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prediction {
    pub mine: u32,
    pub mine_lost: u32,
    pub theirs: u32,
    pub theirs_lost: u32,
}

impl Prediction {
    /// Whether the fight is worth taking: the enemy loses at least `percent` of
    /// what this side loses (120 means a fifth more), and loses something.
    pub fn worth_it(&self, percent: u32) -> bool {
        self.theirs_lost > 0 && self.theirs_lost as u64 * 100 >= self.mine_lost as u64 * percent as u64
    }

    /// Whether this side wins clearly enough to go looking for the fight: most of
    /// the enemy destroyed, at half the cost or less, with most of this side left.
    pub fn decisive(&self) -> bool {
        self.theirs_lost as u64 * 10 >= self.theirs as u64 * 7 && self.mine_lost as u64 * 2 <= self.mine as u64 && self.worth_it(150)
    }

    /// Whether this side wins outright: the enemy all but wiped out, with a fair
    /// part of this side left.
    pub fn wins(&self) -> bool {
        self.theirs_lost as u64 * 10 >= self.theirs as u64 * 9 && (self.mine_lost as u64) * 10 <= self.mine as u64 * 7
    }
}

thread_local! {
    /// The tactical level fights are tried out at: the level of the bot that's
    /// asking (set as its turn begins), from level 3. Before that, level 0, as
    /// the fights were always tried.
    static TRIED_AT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Sets the level fights are tried out at, for the bot whose turn it is: its
/// own from level 3 (it then tries fights with the small decisions it would
/// really make, and takes the enemy to be as good), 0 below that.
pub fn try_fights_at(level: u8) {
    TRIED_AT.with(|l| l.set(if level >= 3 { level } else { 0 }));
}

/// Whether a big fight tried by the bot whose turn it is, is cut down to a fair share of both
/// sides (`AT_MOST`) as it's set up, so that nobody has to beforehand.
pub(crate) fn cuts_down() -> bool {
    TRIED_AT.with(|l| l.get()) >= 5
}

const FIELD_W: i32 = 72;
const FIELD_H: i32 = 48;

/// Tries a fight: `mine` (player `me`'s) against `theirs`, from where everything
/// stands, for up to `seconds`. A side with buildings that shoot makes its stand
/// at them; a side without goes for the other. With `skilled`, both sides' units
/// are run by the tactical layer's small decisions (targets, stepping back,
/// kiting, abilities), as they would be in the match; without, by their reflexes.
pub fn predict(base: &Game, me: u8, mine: &Side, theirs: &Side, seconds: u32, skilled: bool) -> Prediction {
    Trial::new(base, me, mine, theirs, seconds, skilled, false).map_or_else(Prediction::default, Trial::run)
}

/// Tries running away instead: `mine` make straight off, away from `theirs`,
/// who give chase (their buildings stay where they are, of course). What comes
/// back is as for a fight; what matters in it is how much of `mine` was caught.
pub fn escape(base: &Game, me: u8, mine: &Side, theirs: &Side, seconds: u32) -> Prediction {
    Trial::new(base, me, mine, theirs, seconds, true, true).map_or_else(Prediction::default, Trial::run)
}

/// A fight still to be tried. Everything it needs is its own (what its
/// practice field is made from, the two sides, and what the match says they're
/// worth), so it can be run on another thread, and it comes out the same
/// wherever it's run. (The field is only made, and the sides put on it, when
/// it's run: with big armies that takes thousandths of a second.)
pub struct Trial {
    field: FieldLike,
    me: u8,
    mine: Side,
    theirs: Side,
    /// The middle of each side, as the match has it.
    middles: (Pos, Pos),
    /// What each side's units are worth, unit by unit, and each of its
    /// buildings' width, height and cost: as the match has them.
    worths: [Vec<u32>; 2],
    plots: [Vec<(i32, i32, u64)>; 2],
    seconds: u32,
    skilled: bool,
    flee: bool,
    /// The level its small decisions are made at (`try_fights_at`).
    level: u8,
    /// How many of how many units are in it, where it's a share of a bigger one (`AT_MOST`).
    share: (u64, u64),
    /// The research this side has done, where that's to count (`knowing`).
    research: BTreeMap<String, u32>,
}

// (A trial has to be able to go to another thread.)
const _: fn() = || {
    fn sendable<T: Send>() {}
    sendable::<Trial>();
};

impl Trial {
    /// A fight to try (see `predict`), or with `flee` a running away (see
    /// `escape`). `None` if a side has nothing in it: there's no fight to try.
    pub fn new(base: &Game, me: u8, mine: &Side, theirs: &Side, seconds: u32, skilled: bool, flee: bool) -> Option<Trial> {
        let level = TRIED_AT.with(|l| l.get());
        let turned;
        let (mine, theirs) = if level >= 4 {
            turned = Trial::the_same_way_round(base, mine, theirs);
            (&turned.0, &turned.1)
        } else {
            (mine, theirs)
        };
        let all = mine.units.len() + theirs.units.len();
        let (cut, mut share) = (cuts_down() && all > AT_MOST, (1, 1));
        let fewer;
        let (mine, theirs) = if cut {
            share = (AT_MOST as u64, all as u64);
            fewer = [mine, theirs].map(|side| side.share(base, AT_MOST as i64, all as i64));
            (&fewer[0], &fewer[1])
        } else {
            (mine, theirs)
        };
        let (Some(a), Some(b)) = (mine.units_middle(), theirs.middle(base)) else { return None };
        let a = if flee { a } else { mine.middle(base).unwrap_or(a) };
        // (What's tried, turned the way it's tried: the same for both sides
        // of a match and its image.)
        crate::trace::say(|| {
            let side = |s: &Side| format!("{:?} and {:?}", s.units.iter().map(|u| (u.kind, u.pos.x, u.pos.y, u.hp)).collect::<Vec<_>>(), s.buildings.iter().map(|b| (b.kind, b.x, b.y)).collect::<Vec<_>>());
            format!("player {me} tries, for {seconds} s{}{}, from {a:?} and {b:?}: {} against {}", if skilled { ", skilled" } else { "" }, if flee { ", fleeing" } else { "" }, side(mine), side(theirs))
        });
        let worths = [mine, theirs].map(|side| side.units.iter().map(|u| worth(base, u.kind)).collect());
        let plots = [mine, theirs].map(|side| {
            let plot = |b: &SimBuilding| {
                let k = &base.building_kinds[b.kind];
                (k.w, k.h, (k.cost.matter + k.cost.energy) as u64)
            };
            side.buildings.iter().map(plot).collect()
        });
        Some(Trial { field: FieldLike::of(base), me, mine: mine.clone(), theirs: theirs.clone(), middles: (a, b), worths, plots, seconds, skilled, flee, level, share, research: BTreeMap::new() })
    }

    /// The same fight with this side's units as its research has made them.
    pub fn knowing(mut self, research: &BTreeMap<String, u32>) -> Trial {
        self.research = research.clone();
        self
    }

    /// The two sides with the map turned over, east to west or north to south
    /// or both, so that the enemy is to the south and east: from bot v4's, a
    /// fight is tried the same way round whichever end of the map asks.
    ///
    /// The two players of a match look at each other from opposite ends, and a
    /// fight turned round isn't the same fight: it doesn't come out quite the
    /// same (a 2x2 beetle's shot leaves sooner facing some ways than others,
    /// for one), and an army was laid out for it in rows that went the same way
    /// by the compass, the first units listed at the back of player 1's army
    /// and the front of player 2's (`Tactics::placed`). So the same question,
    /// could I hold my base against an army like my own, was a different fight
    /// for each: of thirteen armies tried on the demo map, one player was told
    /// it could and the other that it couldn't for nine. Twelve Zerglings:
    /// player 1 couldn't, player 2 could. Twelve Hydralisks: the other way
    /// about. A bot told it can't hold makes army before workers, so one side
    /// of a match between equals fell behind, and which side went by the team.
    ///
    /// Which side of the other each is on is worked out from the two middles
    /// as they are, not as whole numbers. (Rounded, two middles a sub-pixel
    /// apart north to south came out level from one end of a map and not from
    /// the other, so one side's fight was turned over and its twin's wasn't:
    /// the same question got two answers, ten minutes into a match on
    /// Causeways. maps/README.md, "Found while drawing them", 3r.) And when
    /// they are level, it's the side of the map this side is on that says.
    fn the_same_way_round(base: &Game, mine: &Side, theirs: &Side) -> (Side, Side) {
        if mine.units.is_empty() || theirs.is_empty() {
            return (mine.clone(), theirs.clone());
        }
        let (w, h) = (base.world.map.width() as i32, base.world.map.height() as i32);
        // Each middle as a sum and a count.
        let sum = |pts: &[Pos]| (pts.iter().map(|p| p.x as i64).sum::<i64>(), pts.iter().map(|p| p.y as i64).sum::<i64>(), pts.len() as i64);
        let a = sum(&mine.units.iter().map(|u| u.pos).collect::<Vec<_>>());
        let b = sum(&if theirs.buildings.is_empty() {
            theirs.units.iter().map(|u| u.pos).collect::<Vec<_>>()
        } else {
            theirs.buildings.iter().map(|s| Pos::new(s.x * TILE + base.building_kinds[s.kind].w * TILE / 2, s.y * TILE + base.building_kinds[s.kind].h * TILE / 2)).collect()
        });
        let over = |mine: i64, theirs: i64, across: i32| match (theirs * a.2).cmp(&(mine * b.2)) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => mine * 2 > a.2 * (across * TILE) as i64,
        };
        let (over_x, over_y) = (over(a.0, b.0, w), over(a.1, b.1, h));
        let turn = |side: &Side| Side {
            units: side.units.iter().map(|u| SimUnit { pos: Pos::new(if over_x { w * TILE - u.pos.x } else { u.pos.x }, if over_y { h * TILE - u.pos.y } else { u.pos.y }), ..*u }).collect(),
            buildings: side
                .buildings
                .iter()
                .map(|s| {
                    let k = &base.building_kinds[s.kind];
                    SimBuilding { kind: s.kind, x: if over_x { w - s.x - k.w } else { s.x }, y: if over_y { h - s.y - k.h } else { s.y } }
                })
                .collect(),
        };
        (turn(mine), turn(theirs))
    }

    /// How many units there are in it, on both sides.
    pub fn units(&self) -> usize {
        self.mine.units.len() + self.theirs.units.len()
    }

    /// The two sides as they'll stand.
    #[cfg(test)]
    pub(crate) fn sides(&self) -> [&Side; 2] {
        [&self.mine, &self.theirs]
    }

    /// Sets it up on its practice field, and runs it to the end.
    pub fn run(self) -> Prediction {
        let Trial { field, me, mine, theirs, middles: (a, b), worths, plots, seconds, skilled, flee, level, share, research } = self;
        let mut g = field.make(FIELD_W as usize, FIELD_H as usize);
        g.players[me as usize - 1].research = research;
        let enemy = 3 - me;
        // The field's middle is halfway between the two sides; for running away,
        // nearer the enemy's, to leave room to run.
        let mut mid = Pos::new(((a.x as i64 + b.x as i64) / 2) as i32, ((a.y as i64 + b.y as i64) / 2) as i32);
        let d = a.dist(b).max(1);
        let away = |from: Pos, by: i64| Pos::new(from.x + ((a.x - b.x) as i64 * by / d) as i32, from.y + ((a.y - b.y) as i64 * by / d) as i32);
        if flee {
            mid = away(mid, 12 * TILE as i64);
        }
        let centre = Pos::new(FIELD_W * TILE / 2, FIELD_H * TILE / 2);
        let place = |p: Pos| Pos::new((p.x - mid.x + centre.x).clamp(2 * TILE, (FIELD_W - 2) * TILE), (p.y - mid.y + centre.y).clamp(2 * TILE, (FIELD_H - 2) * TILE));
        let mut brought = [0u64, 0u64];
        let mut ids: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
        let mut towers: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
        for (i, (side, owner)) in [(&mine, me), (&theirs, enemy)].into_iter().enumerate() {
            for (b, &(w, h, cost)) in side.buildings.iter().zip(&plots[i]).filter(|_| !(flee && owner == me)) {
                let at = place(Pos::new(b.x * TILE, b.y * TILE));
                let (x, y) = ((at.x / TILE).clamp(1, FIELD_W - w - 1), (at.y / TILE).clamp(1, FIELD_H - h - 1));
                towers[i].push(g.add_building(b.kind, owner, x, y, true));
                brought[i] += cost;
            }
            for (u, &value) in side.units.iter().zip(&worths[i]) {
                let id = g.spawn_unit(owner, u.kind, place(u.pos));
                let max = g.max_hp(u.kind).max(1);
                if let Some(f) = g.fighters.get_mut(&id) {
                    f.hp = u.hp.clamp(1, max);
                }
                brought[i] += value as u64 * u.hp.clamp(1, max) as u64 / max as u64;
                ids[i].push(id);
            }
        }
        // Where each side goes.
        let (fa, fb) = (place(a), place(b));
        let goal = |own_towers: bool, own: Pos, other: Pos| if own_towers { own } else { other };
        let mut goals = [goal(!mine.buildings.is_empty(), fa, fb), goal(!theirs.buildings.is_empty(), fb, fa)];
        if flee {
            // Straight away from the enemy, as far as the field goes; the enemy after.
            let to = place(away(a, 60 * TILE as i64));
            goals = [to, to];
            g.order_move_units(&ids[0], to);
        } else {
            g.order_attack_move(&ids[0], goals[0]);
        }
        g.order_attack_move(&ids[1], goals[1]);
        // From bot v4's, neither side of a tried fight gets a head start. As it
        // was, the field's clock started at nought, each side made its small
        // decisions on its player's own ticks, and nobody on the field could see
        // until its first step. So player 2's side decided blind at the start and
        // next six ticks on, player 1's decided three ticks in, and an even fight
        // went player 1's way whichever bot asked: six Siege Tanks a side from six
        // tiles apart, 80 times in 80. Both bots of a match were told so, and the
        // one made sure of itself and the other shy: Terran against itself went to
        // player 1 27 times in 27. Now the field sees before it starts, both sides
        // decide on the same ticks, and they take turns at going first.
        let level_field = level >= 4;
        if level_field {
            g.see_now();
        }
        // Each side's small decisions (with `skilled`), and where it's going.
        let mut minds: Vec<(Intel, Tactics, Pos)> = Vec::new();
        if skilled {
            for (i, owner) in [me, enemy].into_iter().enumerate() {
                if flee && owner == me {
                    continue;
                }
                let intel = Intel::new(&g, owner);
                let mut t = Tactics::new(&g, &intel, 1);
                // Whether to fight is what's being asked, so no second-guessing inside.
                t.sim = false;
                t.level = level;
                if level_field {
                    t.skirmish_phase = Some(0);
                }
                minds.push((intel, t, goals[i]));
            }
        }

        let _ = towers;
        let ticks = seconds * TICKS_PER_SECOND;
        let left = |g: &Game, i: usize| -> u64 {
            let owner = if i == 0 { me } else { enemy };
            let units: u64 = g
                .world
                .units
                .iter()
                .filter(|u| u.owner == owner)
                .map(|u| {
                    let max = g.max_hp(u.kind).max(1) as u64;
                    worth(g, u.kind) as u64 * g.fighter(u.id).map_or(0, |f| f.hp.max(0)) as u64 / max
                })
                .sum();
            let buildings: u64 = g
                .buildings
                .iter()
                .filter(|b| b.owner == owner)
                .map(|b| {
                    let k = &g.building_kinds[b.kind];
                    (k.cost.matter + k.cost.energy) as u64 * b.hp.max(0) as u64 / k.hp.max(1) as u64
                })
                .sum();
            units + buildings
        };
        // (A unit that only strikes in another form counts before it's switched.)
        let alive = |g: &Game, owner: u8| g.world.units.iter().any(|u| u.owner == owner && crate::intel::fights(g, u.kind)) || g.buildings.iter().any(|b| b.owner == owner);
        let mut quiet = 0;
        let mut before = (left(&g, 0), left(&g, 1));
        for t in 0..ticks {
            // (On a level field the two sides take turns at deciding first: the
            // one that decides second has seen the other's orders.)
            let last_first = level_field && (t as u64 / MICRO_EVERY) % 2 == 1;
            let n = minds.len();
            for i in 0..n {
                let (intel, tactics, objective) = &mut minds[if last_first { n - 1 - i } else { i }];
                tactics.skirmish(&mut g, intel, *objective);
            }
            g.step();
            if !alive(&g, me) || !alive(&g, enemy) {
                break;
            }
            // Nothing has been hurt for five seconds after the start: it's over, or
            // the sides can't reach each other.
            if t % TICKS_PER_SECOND == 0 {
                let now = (left(&g, 0), left(&g, 1));
                quiet = if now == before { quiet + 1 } else { 0 };
                before = now;
                if quiet >= 5 && t > 8 * TICKS_PER_SECOND {
                    break;
                }
            }
        }
        let whole = |part: u64| (part * share.1 / share.0) as u32;
        let lost = |i: usize| whole(brought[i].saturating_sub(left(&g, i)));
        Prediction { mine: whole(brought[0]), mine_lost: lost(0), theirs: whole(brought[1]), theirs_lost: lost(1) }
    }
}

// ---- Fights tried ahead of time ----

/// The answer to something that was asked about ahead of time (`ask`,
/// `ask_for`): there already, or on its way from a helper thread. (And its
/// number, for `watch`.)
pub struct Answer<T = Prediction>(Coming<T>, u64);

enum Coming<T> {
    Here(T),
    From(std::sync::mpsc::Receiver<T>, Unbegun),
}

/// Something to be worked out that nobody has begun on, for whoever gets to it first: a helper
/// thread, or the asker come for the answer. `None` once it's begun.
type Waiting = std::sync::Arc<std::sync::Mutex<Option<Job>>>;

/// The asker's hold on it. Let go of, because the answer was taken or isn't wanted any more, it
/// isn't begun on at all.
struct Unbegun(Waiting);

impl Unbegun {
    fn take(&self) -> Option<Job> {
        self.0.lock().unwrap().take()
    }
}

impl Drop for Unbegun {
    fn drop(&mut self) {
        self.take();
    }
}

impl<T> Answer<T> {
    /// The answer, waiting for it if it's still being worked out. (So the
    /// tick an answer is taken on is all that decides what a bot does with
    /// it, never how long the working out took.)
    pub fn take(self) -> T {
        let Answer(coming, n) = self;
        match coming {
            Coming::Here(answer) => {
                note(|| Watched::Taken { n, waited: std::time::Duration::ZERO });
                answer
            }
            Coming::From(from, unbegun) => {
                if let Ok(answer) = from.try_recv() {
                    note(|| Watched::Taken { n, waited: std::time::Duration::ZERO });
                    return answer;
                }
                // (Counted, for keeping an eye on how often the game's held up.)
                let since = std::time::Instant::now();
                // (Every helper's still busy with something else: sooner done here than waited for.)
                if let Some(job) = unbegun.take() {
                    job();
                }
                let answer = from.recv().expect("something asked of a helper thread never came back");
                let waited = since.elapsed();
                WAITED.fetch_add(1, Relaxed);
                WAITED_NANOS.fetch_add(waited.as_nanos() as u64, Relaxed);
                note(|| Watched::Taken { n, waited });
                answer
            }
        }
    }
}

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static ASKED: AtomicU64 = AtomicU64::new(0);
static WAITED: AtomicU64 = AtomicU64::new(0);
static WAITED_NANOS: AtomicU64 = AtomicU64::new(0);

/// For keeping an eye on the helper threads: how many things have been asked
/// about ahead of time since the program started, how many of the answers the
/// asker had to wait for (none, without helper threads: those are worked out
/// when they're asked about), and how long those waits came to.
pub fn waits() -> (u64, u64, std::time::Duration) {
    (ASKED.load(Relaxed), WAITED.load(Relaxed), std::time::Duration::from_nanos(WAITED_NANOS.load(Relaxed)))
}

/// What became of one thing asked about ahead of time, told while somebody's
/// watching (`watch`): it was asked about, with what it was and how many
/// units were in it; it was worked out, and how long that took; and its
/// answer was taken, and how long the asker had to wait for it.
#[derive(Clone, Debug)]
pub enum Watched {
    Asked { n: u64, what: String, units: usize },
    Worked { n: u64, took: std::time::Duration },
    Taken { n: u64, waited: std::time::Duration },
}

static WATCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WATCHED: std::sync::Mutex<Vec<Watched>> = std::sync::Mutex::new(Vec::new());

/// From now on everything asked about ahead of time is noted down, for
/// `watched` to give (the `ticktime` example does, to say which questions the
/// game waited for).
pub fn watch() {
    WATCHING.store(true, Relaxed);
}

/// What's been noted since this was last asked.
pub fn watched() -> Vec<Watched> {
    std::mem::take(&mut *WATCHED.lock().unwrap())
}

fn note(what: impl FnOnce() -> Watched) {
    if WATCHING.load(Relaxed) {
        WATCHED.lock().unwrap().push(what());
    }
}

type Job = Box<dyn FnOnce() + Send>;

/// Where what's asked about ahead of time is sent, once there are helper
/// threads to work on it.
static HELPERS: std::sync::OnceLock<Helpers> = std::sync::OnceLock::new();

struct Helpers {
    to: std::sync::Mutex<std::sync::mpsc::Sender<Waiting>>,
    from: std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<Waiting>>>,
    /// How many there are.
    threads: std::sync::Mutex<usize>,
}

/// Starts helper threads, up to this many in all, for good: from now on a fight
/// asked about ahead of time (`ask`) is tried on one of them while the match
/// goes on, and the thread that asked only waits if it comes for the answer
/// before it's ready.
/// The game's window does this, so a long fight to try doesn't hold a tick
/// up. Nothing a bot does changes with it: a trial comes out the same wherever
/// it's run, and its answer is taken on the same tick either way.
pub fn use_helpers(threads: usize) {
    if threads == 0 {
        return;
    }
    let helpers = HELPERS.get_or_init(|| {
        let (to, from) = std::sync::mpsc::channel::<Waiting>();
        Helpers { to: std::sync::Mutex::new(to), from: std::sync::Arc::new(std::sync::Mutex::new(from)), threads: std::sync::Mutex::new(0) }
    });
    let mut there = helpers.threads.lock().unwrap();
    for i in *there..threads {
        let from = helpers.from.clone();
        let spawned = std::thread::Builder::new().name(format!("fights-{i}")).spawn(move || {
            loop {
                // (Each lock is let go of before the job is run.)
                let waiting = from.lock().unwrap().recv();
                let Ok(waiting) = waiting else { break };
                let job = waiting.lock().unwrap().take();
                if let Some(job) = job {
                    job();
                }
            }
        });
        // (With no thread to be had, a fight's tried when its answer is wanted.)
        if spawned.is_err() {
            break;
        }
        *there += 1;
    }
}

/// How many helper threads suit this machine: its cores but two (the game's
/// own thread, and one to spare), at least one and at most four.
pub fn helpers_for_this_machine() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(2)).clamp(1, 4)
}

/// Asks for a fight to be tried, for an answer to be taken later: on a helper
/// thread if there are any (`use_helpers`), otherwise here and now. `None` is
/// no fight at all (see `Trial::new`), and its answer is that nothing was
/// brought or lost, as `predict` has it.
/// `what` it's about is for `watch`.
pub fn ask(what: impl std::fmt::Debug, trial: Option<Trial>) -> Answer {
    match trial {
        Some(trial) => ask_for(what, trial.units(), move || trial.run()),
        None => Answer(Coming::Here(Prediction::default()), 0),
    }
}

/// The same for any piece of work that's its own (it borrows nothing): on a
/// helper thread if there are any, otherwise here and now. What it's about,
/// and how many units are in it, are for `watch`.
pub fn ask_for<T: Send + 'static>(what: impl std::fmt::Debug, units: usize, work: impl FnOnce() -> T + Send + 'static) -> Answer<T> {
    let n = ASKED.fetch_add(1, Relaxed) + 1;
    note(|| Watched::Asked { n, what: format!("{what:?}"), units });
    let work = move || {
        let since = std::time::Instant::now();
        let answer = work();
        note(|| Watched::Worked { n, took: since.elapsed() });
        answer
    };
    let Some(helpers) = HELPERS.get() else { return Answer(Coming::Here(work()), n) };
    let (to, from) = std::sync::mpsc::channel();
    let job: Job = Box::new(move || {
        let _ = to.send(work());
    });
    // (With nobody listening after all, it's done when its answer's taken.)
    let waiting: Waiting = std::sync::Arc::new(std::sync::Mutex::new(Some(job)));
    let _ = helpers.to.lock().unwrap().send(waiting.clone());
    Answer(Coming::From(from, Unbegun(waiting)), n)
}
