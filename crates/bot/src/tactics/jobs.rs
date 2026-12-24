//! Who does what: one table for every unit that isn't simply the army's (from level 5).
//!
//! The scouts, the raids and the guards each used to keep a set of their own, and `fighters`
//! took one set after another away; a unit could be in two of them, and every new use for a
//! fighter was one more set to remember everywhere. Here a unit has one job or none. Those
//! with none are the army's.
//!
//! The table's filled once a second, always in the same order: the scouts keep theirs, then
//! the raids have who they need, then the guards (`field::decide5`). So whoever comes later
//! never takes a unit from whoever came before.
//!
//! - `who_could` asks for units for a job, `put_on` gives them it and `take_off` gives them
//!   back to the army. How many each job may have is in `room` and the two functions by it.
//! - A unit that's boxed in at home or mending gets no job, nor one that's stepping back from
//!   a fight just now. A guard that comes to mend is the army's again. (A raider or a guard
//!   that only steps back for a moment keeps its job.)

use autorts_sim::combat::Fighter;
use autorts_sim::terrain::FAR;
use autorts_sim::world::Unit;

use super::*;

/// What a unit that isn't in the army is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Job {
    /// Out to look at the enemy: `eyes::Lookout` says how it's getting on.
    Scout,
    /// Standing somewhere to see who comes by (`eyes`).
    Watch,
    /// On the raid with this number; or on the way home from one by itself, with 0.
    Raid(u32),
    /// Seeing to the enemy's party with this number (`parties`).
    Guard(u32),
    /// Staying by the army, for what it detects (`eyes`).
    Detect,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Jobs {
    /// Each unit's job, and its strength when it got it.
    who: BTreeMap<u32, (Job, i64)>,
}

impl Jobs {
    pub(super) fn of(&self, id: u32) -> Option<Job> {
        self.who.get(&id).map(|w| w.0)
    }

    /// The units on a job.
    pub(super) fn on(&self, job: Job) -> Vec<u32> {
        self.those(|j| j == job)
    }

    /// The units whose job is one of those meant.
    pub(super) fn those(&self, meant: impl Fn(Job) -> bool) -> Vec<u32> {
        self.who.iter().filter(|(_, w)| meant(w.0)).map(|(id, _)| *id).collect()
    }

    /// The table in words, for `trace`.
    pub(super) fn says(&self) -> String {
        format!("jobs {:?}", self.who.iter().map(|(id, w)| (*id, w.0)).collect::<Vec<_>>())
    }
}

/// What's asked for when a job wants units (`Tactics::who_could`).
pub(super) struct Need {
    /// Where they're wanted: those who'd get there first are taken,
    pub to: Pos,
    /// and nobody who'd take longer than this, in seconds.
    pub within: i64,
    /// They're taken until they're this strong together,
    pub strength: i64,
    /// or this many.
    pub count: usize,
}

/// How many scouts a side wants out, with so many fighters to spare: one, and two once it has
/// a proper army.
pub(super) fn scouts_wanted(fighters: usize) -> usize {
    if fighters >= 15 { 2 } else { 1 }
}

/// The guards together are a half of the army at most.
const GUARDS_AT_MOST: i64 = 2;

impl Tactics {
    /// The raids together are this part of the army at most: a quarter, or a sixth when home
    /// needs what it has.
    pub(super) fn raid_share(&self) -> i64 {
        if self.towers_wanted { 6 } else { 4 }
    }

    /// How many more units a job may have, and how much more strength.
    fn room(&self, g: &Game, intel: &Intel, job: Job) -> (usize, i64) {
        let all: Vec<u32> = self.everyone(g).into_iter().filter(|&id| !matches!(self.jobs.of(id), Some(Job::Scout | Job::Watch))).collect();
        let strength = |ids: &[u32]| power(g, intel, ids);
        match job {
            Job::Scout => (scouts_wanted(all.len()).saturating_sub(self.jobs.on(Job::Scout).len()), i64::MAX),
            // (How many watchers there are to be goes by what they're worth: `eyes`.)
            Job::Watch | Job::Detect => (usize::MAX, i64::MAX),
            Job::Raid(_) => (usize::MAX, strength(&all) / self.raid_share() - strength(&self.jobs.those(|j| matches!(j, Job::Raid(_))))),
            Job::Guard(_) => (usize::MAX, strength(&all) / GUARDS_AT_MOST - strength(&self.jobs.those(|j| matches!(j, Job::Guard(_))))),
        }
    }

    /// Every fighter this side has, whatever it's doing.
    pub(super) fn everyone(&self, g: &Game) -> Vec<u32> {
        g.world.units.iter().filter(|u| u.owner == self.me && !u.hidden && self.kinds[u.kind].fighter).map(|u| u.id).collect()
    }

    /// The army, the guards and what detects: whoever would be there if home were attacked.
    pub(super) fn at_home(&self, g: &Game) -> Vec<u32> {
        if !self.own5() {
            return self.fighters(g);
        }
        self.everyone(g).into_iter().filter(|&id| matches!(self.jobs.of(id), None | Some(Job::Guard(_) | Job::Detect))).collect()
    }

    /// Who could do a job: fighters with none (for a scout anybody with none, workers as well)
    /// that `fit` says would do, those who'd be there first by the way they'd have to walk. As
    /// many as it takes for what's needed, or as many as the job may have. It may come to less
    /// than was asked for: whoever asks sees whether it's enough, and then puts them on it
    /// (`put_on`).
    ///
    /// Of two that would take as long it's the one that's first as this side reads the map.
    pub(super) fn who_could(&self, g: &Game, intel: &Intel, job: Job, need: &Need, fit: impl Fn(&Unit, &Fighter) -> bool) -> Vec<u32> {
        let (most, strongest) = self.room(g, intel, job);
        let able: Vec<&Unit> = g
            .world
            .units
            .iter()
            .filter(|u| u.owner == self.me && !u.hidden && self.kinds[u.kind].mobile && self.jobs.of(u.id).is_none())
            // (Workers have an attack too. Sent out as guards they died by the dozen and nobody
            // was at work: only a scout may be one, or a unit that can't fight.)
            // (What detects may have no attack at all.)
            .filter(|u| self.kinds[u.kind].fighter || job == Job::Scout || job == Job::Detect && !self.kinds[u.kind].worker)
            .filter(|u| !self.stuck.contains(&u.id) && !self.mending.contains(&u.id) && !self.pulled.contains_key(&u.id))
            .filter(|u| g.fighter(u.id).is_some_and(|f| f.morph.is_none() && f.locked == 0 && fit(u, f)))
            .collect();
        let way = self.walks_to(g, need.to, able.iter().any(|u| !g.world.kinds[u.kind].flies()));
        let mut near: Vec<(i64, (i64, i64), u32)> = able
            .iter()
            .map(|u| (way(u), intel.frame.key(u.pos), u.id))
            .filter(|n| n.0 <= need.within * TICKS_PER_SECOND as i64)
            .collect();
        near.sort();
        let mut ids = Vec::new();
        let mut sum = 0;
        for (_, _, id) in near {
            if sum >= need.strength || ids.len() >= need.count.min(most) {
                break;
            }
            let p = intel.unit_power(g, id);
            if sum + p <= strongest {
                sum += p;
                ids.push(id);
            }
        }
        ids
    }

    /// How many ticks each unit would take to walk (or fly) to a place. The way's measured for
    /// the smallest walker, whoever it's asked for: near enough, and one field does for all.
    fn walks_to(&self, g: &Game, to: Pos, anyone_walks: bool) -> impl Fn(&Unit) -> i64 {
        let walk = g.world.layers.iter().position(|l| l.mask == autorts_sim::terrain::WALK && l.clear == 0).filter(|_| anyone_walks);
        let field = walk.and_then(|l| {
            let layer = &g.world.layers[l];
            layer.open_near_of(to, &[], Some(self.home)).map(|goal| (layer.w, flow_field(layer, goal)))
        });
        let kinds: Vec<(i64, bool)> = g.world.kinds.iter().map(|k| ((k.speed as i64).max(1), k.flies())).collect();
        move |u: &Unit| {
            let (speed, flies) = kinds[u.kind];
            let straight = u.pos.dist(to);
            let far = match &field {
                Some((w, field)) if !flies => {
                    let (x, y) = u.pos.tile();
                    match field[(y * w + x) as usize] {
                        // (Up a cliff, where only climbers go.)
                        FAR => straight * 3 / 2,
                        cost => (cost as i64 * T / 10).max(straight),
                    }
                }
                _ => straight,
            };
            far / speed
        }
    }

    /// Gives units a job. They're the army's no longer, nor any other job's.
    pub(super) fn put_on(&mut self, g: &Game, intel: &Intel, job: Job, ids: &[u32]) {
        for &id in ids {
            if self.jobs.of(id) != Some(job) {
                self.take_off(&[id]);
                self.jobs.who.insert(id, (job, intel.unit_power(g, id)));
            }
            self.army.remove(&id);
        }
    }

    /// Takes units off whatever they're on: they're the army's again.
    pub(super) fn take_off(&mut self, ids: &[u32]) {
        for id in ids {
            if let Some((job @ (Job::Scout | Job::Watch), _)) = self.jobs.who.remove(id) {
                self.scouts.remove(id);
                self.own_scouts.remove(id);
                self.lookout.forget(*id);
                self.end_walk((job, *id));
            }
        }
    }

    /// Before the table's filled each second: the dead leave it, and those who can't do what
    /// they were on.
    pub(super) fn tidy_jobs(&mut self, g: &Game) {
        for (id, (job, strength)) in self.jobs.who.clone() {
            let there = g.world.unit(id).is_some();
            // (Lost scouts are the scouts' own to count: `eyes`.)
            let off = match job {
                Job::Scout | Job::Watch => !there,
                Job::Detect => !there || self.stuck.contains(&id),
                Job::Raid(_) => !there || self.stuck.contains(&id),
                Job::Guard(_) => !there || self.stuck.contains(&id) || self.mending.contains(&id),
            };
            if !off {
                continue;
            }
            if let Job::Guard(party) = job
                && !there
            {
                self.parties.cost_a_guard(party, strength);
            }
            self.jobs.who.remove(&id);
            // (One that died on its way home hurt: the way it was going is done with.)
            if job == super::raids::HURT_ONES {
                self.end_walk((job, id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    /// The table says who scouts, who raids and who guards, and nothing else says otherwise:
    /// all through some matches with drafted decks, a second at a time. Nobody in it is dead
    /// or in the army as well, everybody on a raid or a scouting trip is in it as that, there
    /// are never more scouts than there should be, and every guard's on a party that's there.
    #[test]
    fn everybody_has_one_job_or_none_all_match_long() {
        // (Two matches at once.)
        let seen: Vec<BTreeSet<&str>> = std::thread::scope(|scope| {
            let played: Vec<_> = [(1u64, ["v5", "v5"]), (3, ["person5", "v5"])].map(|(seed, bots)| scope.spawn(move || jobs_all_through(seed, bots))).into_iter().collect();
            played.into_iter().map(|m| m.join().unwrap()).collect()
        });
        let seen: BTreeSet<&str> = seen.into_iter().flatten().collect();
        assert_eq!(seen.len(), 3, "somebody did each of the jobs: {seen:?}");
    }

    /// Plays nine minutes with the table looked over every second, and says which jobs there
    /// were.
    fn jobs_all_through(seed: u64, bots: [&str; 2]) -> BTreeSet<&'static str> {
        use crate::matches::{Setup, step};
        use autorts_sim::cards::{self, Deck};
        let mut seen = BTreeSet::new();
        let mut s = Setup::new([0, 0], bots, seed, 9);
        s.custom = [0, 1].map(|i| Some(cards::faction(&Deck::drafted_on((seed as usize + i) % cards::setups().len(), seed * 2 + i as u64)).unwrap().to_toml()));
        let (mut g, mut bots) = s.start().unwrap();
        // Who was dead a second ago, of those in the table.
        let mut dead: BTreeSet<u32> = BTreeSet::new();
        // And each side's guards that were boxed in. (Who's boxed in is looked at after the
        // guards have been sent.)
        let mut boxed = [BTreeSet::new(), BTreeSet::new()];
        while g.world.tick < 9 * 60 * TICKS_PER_SECOND as u64 && g.winner().is_none() {
            step(&mut g, &mut bots);
            for (b, boxed) in bots.iter().zip(&mut boxed) {
                let t = b.tactics.as_ref().unwrap();
                // (Just after its second's thinking.)
                if !(g.world.tick - 1 + t.turn as u64 * 3).is_multiple_of(TICKS_PER_SECOND as u64) {
                    continue;
                }
                let at = format!("seed {seed}, {} s, {}", g.world.tick / TICKS_PER_SECOND as u64, b.name);
                let scouts = t.jobs.on(Job::Scout);
                assert_eq!(scouts, t.scouts.keys().copied().collect::<Vec<_>>(), "{at}: the scouts");
                assert!(scouts.len() <= 2, "{at}: {} scouts", scouts.len());
                let raiders = t.jobs.those(|j| matches!(j, Job::Raid(_)));
                let raids: BTreeSet<Job> = raiders.iter().filter_map(|&id| t.jobs.of(id)).filter(|j| *j != Job::Raid(0)).collect();
                assert!(raids.len() <= 1 && raids.iter().all(|&j| t.jobs.on(j).len() <= 5) && t.raid.is_none(), "{at}: one raid at a time, and none of the older bots' kind: {raiders:?}");
                let guards = t.jobs.those(|j| matches!(j, Job::Guard(_)));
                for (id, (job, _)) in &t.jobs.who {
                    assert!(!t.army.contains(id), "{at}: {id} is {job:?} and in the army");
                    assert!(g.world.unit(*id).is_none_or(|u| u.owner == b.player), "{at}: {id}, {job:?}");
                    assert!(matches!(job, Job::Scout | Job::Detect) || g.world.unit(*id).is_none_or(|u| t.kinds[u.kind].fighter), "{at}: {id}, {job:?}, doesn't fight");
                    assert!(!matches!(job, Job::Guard(_)) || (t.guards_at(*id).is_some() && !t.mending.contains(id) && !(t.stuck.contains(id) && boxed.contains(id))), "{at}: {id}, {job:?}");
                    assert!(t.is_scout(*id) == matches!(job, Job::Scout | Job::Watch) && t.raiding(*id) == matches!(job, Job::Raid(_)), "{at}: {id}, {job:?}");
                }
                *boxed = guards.iter().copied().filter(|id| t.stuck.contains(id)).collect();
                for (n, name) in [(scouts.len(), "scout"), (raiders.len(), "raid"), (guards.len(), "guard")] {
                    if n > 0 {
                        seen.insert(name);
                    }
                }
            }
            // Whoever dies is out of the table within a second.
            if g.world.tick.is_multiple_of(TICKS_PER_SECOND as u64) {
                let now: BTreeSet<u32> = bots.iter().flat_map(|b| b.tactics.as_ref().unwrap().jobs.who.keys().copied()).filter(|&id| g.world.unit(id).is_none()).collect();
                assert!(now.is_disjoint(&dead), "seed {seed}: {now:?} in the table a second after they died");
                dead = now;
            }
        }
        seen
    }

    /// Whoever's asked for is the nearest by the way they'd have to walk, and of two as near
    /// each side takes the other's twin; and one that's boxed in, mending or busy isn't asked.
    #[test]
    fn the_nearest_by_their_walk_are_asked_first() {
        for map in EVEN {
            let (mut g, bots, twin) = begun(map, [0, 0]);
            // (The first workers are given what they fight with on the first tick.)
            g.step();
            let marine = kind(&g, "marine");
            let home = bots[0].intel.home;
            let to = Pos::new(home.x, home.y + 9 * TILE);
            // Four as near as each other all round it, made in an order of their own, and two
            // farther off.
            let around = [(6, 0), (-6, 0), (0, 6), (0, -6), (9, 0), (-9, 0)].map(|(x, y)| Pos::new(to.x + x * TILE, to.y + y * TILE));
            let mut mine = [Vec::new(), Vec::new()];
            for i in [3usize, 5, 1, 4, 0, 2] {
                mine[0].push((g.spawn_unit(1, marine, around[i]), i));
            }
            for i in [1usize, 0, 2, 5, 3, 4] {
                mine[1].push((g.spawn_unit(2, marine, twin(around[i])), i));
            }
            let ask = |bots: &[crate::Bot; 2], i: usize, count: usize| -> Vec<usize> {
                let t = bots[i].tactics.as_ref().unwrap();
                let need = Need { to: if i == 0 { to } else { twin(to) }, within: 20, strength: i64::MAX, count };
                let ids = t.who_could(&g, &bots[i].intel, Job::Guard(1), &need, |_, _| true);
                ids.iter().map(|id| mine[i].iter().find(|m| m.0 == *id).unwrap().1).collect()
            };
            let (a, b) = (ask(&bots, 0, 2), ask(&bots, 1, 2));
            assert_eq!(a, b, "{map}: each other's twins");
            assert!(a.len() == 2 && a.iter().all(|&i| i < 4), "{map}: the nearest: {a:?}");
            let mut bots = bots;
            let id = mine[0].iter().find(|m| m.1 == a[0]).unwrap().0;
            let t = bots[0].tactics.as_mut().unwrap();
            t.stuck.insert(id);
            assert!(!ask(&bots, 0, 3).contains(&a[0]), "{map}: not one that's boxed in");
            let t = bots[0].tactics.as_mut().unwrap();
            t.stuck.clear();
            t.mending.insert(id);
            assert!(!ask(&bots, 0, 3).contains(&a[0]), "{map}: nor one that's mending");
            // (And the guards together are half the army at most: three of six.)
            bots[0].tactics.as_mut().unwrap().mending.clear();
            assert_eq!(ask(&bots, 0, 6).len(), 3, "{map}");
            let [b, _] = &mut bots;
            b.tactics.as_mut().unwrap().put_on(&g, &b.intel, Job::Raid(0), &[id]);
            assert!(!ask(&bots, 0, 3).contains(&a[0]), "{map}: nor one that's on a raid");
            // (Workers have an attack too, and it's not for them.)
            assert!(g.world.units.iter().filter(|u| u.owner == 1 && !g.units[u.kind].gather.is_empty()).count() >= 4);
            let b = &bots[0];
            let need = Need { to: home, within: 60, strength: i64::MAX, count: 20 };
            let ids = b.tactics.as_ref().unwrap().who_could(&g, &b.intel, Job::Guard(1), &need, |_, _| true);
            assert!(ids.iter().all(|id| mine[0].iter().any(|m| m.0 == *id)), "{map}: no worker guards");
        }
    }
}
