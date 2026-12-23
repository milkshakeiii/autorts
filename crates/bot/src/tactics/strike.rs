//! Where bot v5 attacks, and with what in mind (from level 5): the base it would go for with
//! the enemy's whole army there (`plan5`), and where that can't be won, a **strike** at the
//! base with the least to defend it.
//!
//! A strike is tried against those who could be there in time (`defenders_at`) and goes only
//! if it's won clearly. It never goes for a base a raid's after, and it says where it's headed
//! (`headed_for`) so that a raid can go somewhere else.

use super::*;
use super::post::known_middle;

/// A base that a strike was turned back from is left alone for so long, in seconds.
const RESTS: u64 = 60;
/// Whoever could get to a base within so many seconds of a strike would be there to defend it.
/// (With ten, seventeen strikes in twenty-four were turned back or beaten off by an army that
/// had come over, 2026-12-22.)
const IN_TIME: u64 = 20;
/// Two places this near are the same base, in tiles.
const SAME: i64 = 10;

#[derive(Clone, Debug, Default)]
pub(super) struct Strike {
    /// The base it's on its way to, if the attack that's out is a strike.
    pub at: Option<Pos>,
    /// The base asked about a second ago, and whether there was nobody there to fight.
    pub asked: Option<(Pos, bool)>,
    /// Bases left alone, and until when.
    rests: Vec<(Pos, u64)>,
}

impl Tactics {
    /// The base the army's on its way to attack, or at: raids go somewhere else.
    pub(crate) fn headed_for(&self) -> Option<Pos> {
        self.target.filter(|_| self.mode == Mode::Attack)
    }

    /// What an attack would be tried with, as `attack_plan` has it for bot v4. It differs in
    /// what it takes for granted once the army's on its way: what the enemy may have besides what's
    /// known isn't taken to have grown since it set out. (The reckoning goes by what this side
    /// has made: an army was called back because its own side had trained more behind it.)
    ///
    /// With `strike` it's that base, against those who could be there in time.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan5(&self, g: &Game, intel: &Intel, ids: &[u32], from: Pos, looked: bool, on_the_way: bool, strike: Option<Pos>) -> Option<AttackPlan> {
        let keep = strike.or(self.target.filter(|_| on_the_way));
        let mut bases = self.enemy_bases(g, intel);
        // (A campaign's nest is where the map starts it, seen yet or not.)
        let (hx, hy) = intel.tile_of(intel.enemy_home);
        if bases.is_empty() && !self.enemy_trains && !g.explored(self.me, hx, hy) {
            bases.push((intel.enemy_home, Vec::new()));
        }
        let (centre, towers) = match keep.and_then(|k| bases.iter().find(|(c, _)| c.dist(k) < 6 * T)) {
            Some(b) => b.clone(),
            None => bases.into_iter().min_by_key(|(c, _)| (c.dist(from), intel.frame.key(*c)))?,
        };
        let able: Vec<u32> = ids.iter().copied().filter(|id| !self.stuck.contains(id)).collect();
        let mine: Vec<(usize, i64)> = self.side_of(g, intel, &able, from, i64::MAX).units.iter().map(|u| (u.kind, u.hp)).collect();
        // Gathered up, fourteen tiles short of the base.
        let d = centre.dist(from).max(1);
        let stand = if d > 14 * T { Pos::new(centre.x + ((from.x - centre.x) as i64 * 14 * T / d) as i32, centre.y + ((from.y - centre.y) as i64 * 14 * T / d) as i32) } else { from };
        let here = Side { units: Tactics::placed(&mine, stand, self.facing(centre), Tactics::ties(intel)), buildings: Vec::new() };
        let nothing = AttackPlan { centre, first: None, with_workers: None };
        if here.units.is_empty() {
            return Some(nothing);
        }
        let (known, mut estimate) = self.enemy_worth(g, intel, looked);
        if on_the_way {
            estimate = estimate.min(self.field.reckoned_then).max(known);
        }
        let army = match strike {
            Some(_) => Some(self.defenders_at(g, intel, centre)).filter(|d| !d.is_empty() || !towers.is_empty()),
            None => self.enemy_force_worth(g, intel, known, estimate),
        };
        // The enemy's workers count too, when its army alone wouldn't hold: they'd be called
        // out to fight. And with no army known at all, after a look, it's the workers there
        // are to beat.
        let workers: Vec<(usize, i64)> = intel.enemy_workers().filter(|&k| !g.combat_kinds[k].attacks.is_empty()).take(24).map(|k| (k, g.max_hp(k))).collect();
        let mut units = match army {
            Some(units) => units,
            None if looked && strike.is_none() && (!workers.is_empty() || !towers.is_empty()) => Vec::new(),
            None => return Some(nothing),
        };
        let against = |units: &[(usize, i64)]| Side { units: Tactics::placed(units, centre, self.facing(from), Tactics::ties(intel)), buildings: towers.clone() };
        let mut plan = nothing;
        if !units.is_empty() || !towers.is_empty() {
            plan.first = Some(Tactics::scaled(here.clone(), against(&units)));
        }
        // (Only while it has next to no army: later they'd sooner run.)
        if !workers.is_empty() && !on_the_way && strike.is_none() && estimate < 300 {
            units.extend(workers);
            plan.with_workers = Some(Tactics::scaled(here, against(&units)));
        }
        Some(plan)
    }

    /// The enemy's fighters that would be at a place to defend it: those last seen near it, and
    /// those that could get there in time; one that was seen a while ago may have come nearer
    /// since. What the enemy's reckoned to have and hasn't
    /// shown is taken to be about its first base, and half of it to get to one farther off.
    fn defenders_at(&self, g: &Game, intel: &Intel, at: Pos) -> Vec<(usize, i64)> {
        let sec = TICKS_PER_SECOND as u64;
        let reach = |r: &crate::intel::Remembered| 18 * T + g.world.kinds[r.kind].speed as i64 * (IN_TIME * sec + (g.world.tick - r.tick).min(20 * sec)) as i64;
        let mut there: Vec<(usize, i64)> = intel.roster().filter(|r| r.pos.dist(at) < reach(r)).map(|r| (r.kind, r.hp)).collect();
        let (known, estimate) = self.enemy_worth(g, intel, false);
        if estimate > known {
            let mut unseen = self.enemy_force_worth(g, intel, known, estimate).unwrap_or_default();
            for r in intel.roster() {
                if let Some(i) = unseen.iter().position(|e| *e == (r.kind, r.hp)) {
                    unseen.remove(i);
                }
            }
            let near = at.dist(intel.enemy_home) < 45 * T;
            there.extend(unseen.into_iter().step_by(if near { 1 } else { 2 }));
        }
        there.sort();
        there
    }

    /// The base to strike at, if there's one: of those that aren't the enemy's first, a raid's
    /// or just turned back from, the one with the least there to defend it; of several, the
    /// nearest. And whether nobody's known to be there at all.
    fn weakest_base(&self, g: &Game, intel: &Intel, from: Pos, tick: u64) -> Option<(Pos, bool)> {
        let raided = self.raid.as_ref().filter(|r| !r.home).map(|r| r.target);
        let taken = |c: Pos| raided.is_some_and(|r| r.dist(c) < SAME * T) || self.field.strike.rests.iter().any(|r| r.1 > tick && r.0.dist(c) < SAME * T);
        self.enemy_bases(g, intel)
            .into_iter()
            .filter(|(c, _)| c.dist(intel.enemy_home) >= 24 * T && !taken(*c))
            .map(|(c, towers)| {
                let units: u64 = self.defenders_at(g, intel, c).iter().map(|&(k, _)| worth(g, k) as u64).sum();
                let shoot: u64 = towers.iter().map(|b| (g.building_kinds[b.kind].cost.matter + g.building_kinds[b.kind].cost.energy) as u64).sum();
                (units + shoot, c)
            })
            .min_by_key(|&(there, c)| (there, c.dist(from), intel.frame.key(c)))
            .map(|(there, c)| (c, there == 0))
    }

    /// Asks how a strike would go, for the decision a second on.
    pub(super) fn ask_strike(&mut self, g: &Game, intel: &Intel, ids: &[u32], from: Pos, tick: u64) {
        self.forget(&[Q::Strike]);
        self.field.strike.asked = self.weakest_base(g, intel, from, tick);
        if let Some((at, false)) = self.field.strike.asked {
            match self.plan5(g, intel, ids, from, false, false, Some(at)) {
                Some(AttackPlan { first: Some(sides), .. }) => self.ask(Q::Strike, g, &sides, 30, false),
                _ => self.field.strike.asked = None,
            }
        }
    }

    /// The base to strike at, if what was asked a second ago came out well.
    pub(super) fn strike_answer(&mut self) -> Option<Pos> {
        let (at, nobody) = self.field.strike.asked.take()?;
        let p = self.answer(Q::Strike);
        if let Some(p) = p {
            self.last_tried = Some(p);
        }
        (nobody || p.is_some_and(|p| p.decisive())).then_some(at)
    }

    /// Whether nothing's known to be left standing where the strike went.
    pub(super) fn struck(&self, g: &Game, intel: &Intel, at: Pos) -> bool {
        !intel.known.values().any(|k| known_middle(g, k).dist(at) < 8 * T)
    }

    /// The strike's turned back from: its base is left alone for a while. Says whether the
    /// attack was a strike.
    pub(super) fn strike_off(&mut self, tick: u64) -> bool {
        self.field.strike.rests.retain(|r| r.1 > tick);
        let Some(at) = self.field.strike.at.take() else { return false };
        self.field.strike.rests.push((at, tick + RESTS * TICKS_PER_SECOND as u64));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    /// With the enemy's army at one of its bases the strike's at the other, and never at one a
    /// raid's after or just turned back from; alike from both ends. And the army says where it's
    /// headed only while it's on its way.
    #[test]
    fn a_strike_goes_where_theres_least_to_stop_it() {
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [0, 0]);
            let marine = kind(&g, "marine");
            let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
            let hall = g.buildings.iter().find(|b| b.owner == 2).unwrap().kind;
            let (w, h) = (g.building_kinds[hall].w, g.building_kinds[hall].h);
            // Two bases a good way from the enemy's first and from each other.
            let whole = |p: Pos| Pos::new(p.x / TILE * TILE, p.y / TILE * TILE + TILE / 2);
            let bases = [whole(off(enemy, home, 40, 34)), whole(off(enemy, home, 40, -34))];
            // The enemy's army stands at the first, seen just now. (It's of the slowest there are,
            // who couldn't get to the other in time.)
            let slow = (0..g.units.len()).filter(|&k| !g.combat_kinds[k].attacks.is_empty() && g.units[k].gather.is_empty() && g.world.kinds[k].speed > 0).min_by_key(|&k| g.world.kinds[k].speed).unwrap();
            assert!(18 * T + g.world.kinds[slow].speed as i64 * (IN_TIME * TICKS_PER_SECOND as u64) as i64 <= 60 * T, "{map}");
            for i in 0..8 {
                let p = Pos::new(bases[0].x + (i - 4) * TILE, bases[0].y + 3 * TILE);
                g.spawn_unit(2, slow, p);
                g.spawn_unit(1, slow, twin(p));
            }
            // (An eye for each side to see it with.)
            let eye = Pos::new(bases[0].x, bases[0].y + 7 * TILE);
            g.spawn_unit(1, marine, eye);
            g.spawn_unit(2, marine, twin(eye));
            each_looks(&mut g, &mut bots);
            for (i, b) in bots.iter_mut().enumerate() {
                b.intel.known.clear();
                for (n, p) in bases.iter().enumerate() {
                    let p = if i == 0 { *p } else { twin(*p) };
                    b.intel.known.insert(9000 + n as u32, crate::intel::Known { kind: hall, x: (p.x - w * TILE / 2) / TILE, y: (p.y - h * TILE / 2) / TILE, ready_at: 0 });
                }
                assert!(b.intel.roster().count() >= 8, "{map}: {} seen", b.intel.roster().count());
            }
            let ask = |bots: &[crate::Bot; 2], i: usize| {
                let from = if i == 0 { home } else { twin(home) };
                bots[i].tactics.as_ref().unwrap().weakest_base(&g, &bots[i].intel, from, 0).map(|(p, _)| if i == 0 { p } else { twin(p) })
            };
            let near = |p: Option<Pos>, q: Pos| p.is_some_and(|p| p.dist(q) <= 2 * T);
            assert!(near(ask(&bots, 0), bases[1]) && near(ask(&bots, 1), bases[1]), "{map}: {:?} {:?}", ask(&bots, 0), ask(&bots, 1));
            // A raid's after that one: the other then, whatever's there.
            for (i, b) in bots.iter_mut().enumerate() {
                let target = if i == 0 { bases[1] } else { twin(bases[1]) };
                b.tactics.as_mut().unwrap().raid = Some(Raid { units: BTreeSet::new(), target, via: None, arrived: None, workers_seen: 0, home: false, dry: false });
            }
            assert!(near(ask(&bots, 0), bases[0]) && near(ask(&bots, 1), bases[0]), "{map}");
            // And turned back from there, neither.
            let t = bots[0].tactics.as_mut().unwrap();
            t.field.strike.at = Some(bases[0]);
            assert!(t.strike_off(0) && !t.strike_off(0));
            assert_eq!(ask(&bots, 0), None, "{map}");
            let t = bots[0].tactics.as_mut().unwrap();
            t.target = Some(bases[0]);
            assert_eq!(t.headed_for(), None);
            t.mode = Mode::Attack;
            assert_eq!(t.headed_for(), Some(bases[0]));
        }
    }
}
