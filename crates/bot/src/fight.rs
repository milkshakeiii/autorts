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

use autorts_sim::fights::field_like;
use autorts_sim::game::Game;
use autorts_sim::terrain::{Pos, TILE};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::intel::Intel;
use crate::planner::worth;
use crate::tactics::Tactics;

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
}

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

const FIELD_W: i32 = 72;
const FIELD_H: i32 = 48;

/// Tries a fight: `mine` (player `me`'s) against `theirs`, from where everything
/// stands, for up to `seconds`. A side with buildings that shoot makes its stand
/// at them; a side without goes for the other. With `skilled`, both sides' units
/// are run by the tactical layer's small decisions (targets, stepping back,
/// kiting, abilities), as they would be in the match; without, by their reflexes.
pub fn predict(base: &Game, me: u8, mine: &Side, theirs: &Side, seconds: u32, skilled: bool) -> Prediction {
    run(base, me, mine, theirs, seconds, skilled, false)
}

/// Tries running away instead: `mine` make straight off, away from `theirs`,
/// who give chase (their buildings stay where they are, of course). What comes
/// back is as for a fight; what matters in it is how much of `mine` was caught.
pub fn escape(base: &Game, me: u8, mine: &Side, theirs: &Side, seconds: u32) -> Prediction {
    run(base, me, mine, theirs, seconds, true, true)
}

fn run(base: &Game, me: u8, mine: &Side, theirs: &Side, seconds: u32, skilled: bool, flee: bool) -> Prediction {
    let (Some(a), Some(b)) = (mine.units_middle(), theirs.middle(base)) else { return Prediction::default() };
    let a = if flee { a } else { mine.middle(base).unwrap_or(a) };
    let mut g = field_like(base, FIELD_W as usize, FIELD_H as usize);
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
    for (i, (side, owner)) in [(mine, me), (theirs, enemy)].into_iter().enumerate() {
        for b in side.buildings.iter().filter(|_| !(flee && owner == me)) {
            let k = &base.building_kinds[b.kind];
            let at = place(Pos::new(b.x * TILE, b.y * TILE));
            let (x, y) = ((at.x / TILE).clamp(1, FIELD_W - k.w - 1), (at.y / TILE).clamp(1, FIELD_H - k.h - 1));
            towers[i].push(g.add_building(b.kind, owner, x, y, true));
            brought[i] += (k.cost.matter + k.cost.energy) as u64;
        }
        for u in &side.units {
            let id = g.spawn_unit(owner, u.kind, place(u.pos));
            let max = g.max_hp(u.kind).max(1);
            if let Some(f) = g.fighters.get_mut(&id) {
                f.hp = u.hp.clamp(1, max);
            }
            brought[i] += worth(base, u.kind) as u64 * u.hp.clamp(1, max) as u64 / max as u64;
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
            t.level = TRIED_AT.with(|l| l.get());
            minds.push((intel, t, goals[i]));
        }
    }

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
    for t in 0..seconds * TICKS_PER_SECOND {
        for (intel, tactics, objective) in minds.iter_mut() {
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
    let _ = towers;
    let lost = |i: usize| brought[i].saturating_sub(left(&g, i)) as u32;
    Prediction { mine: brought[0] as u32, mine_lost: lost(0), theirs: brought[1] as u32, theirs_lost: lost(1) }
}
