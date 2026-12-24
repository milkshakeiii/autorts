//! What bot v5 sees, and sees to it that it sees (level 5).
//!
//! - **Scouts** go and look: one all the match, two with a proper army. A worker goes first,
//!   in the first minute, and a cheap quick fighter takes over once there are a few. Where to
//!   look next is wherever not having seen it matters most, for how long that's been, less the
//!   way there with its dangers (`next_look`). They walk by careful ways (`route`), stop as
//!   soon as they see what they came to see, and get away from whatever could hit them. The
//!   enemy's workers are no danger: scouts that took fright at them never got a look at a base,
//!   and two workers out scouting danced about each other in the middle of the map for two
//!   minutes (2026-12-22).
//! - **Watchers** stand still, one or two cheap units once there's an army to spare them from,
//!   where the enemy would come by or build next and the army wouldn't see it (`posts`). They
//!   stand to the side of the way, on high ground if there is any: from below nobody sees up.
//!   (They haven't been shown to give a longer warning: see below.)
//! - **What's coming**: enemy fighters out of their own bases and on their way here, whoever
//!   saw them, are told of for either kind of side (`Tactics::coming`).
//! - **What detects** stays by the army once the enemy has, or could have, something that hides.
//!
//! Against bot v5 with the scouts of bot v4, on two seeds, 112 matches each (2026-12-22): 54% won,
//! two points either way; the enemy's new bases first seen 79 seconds after they're begun and not
//! 124, and 12% of them never and not 26%; its first base first seen at 1:50 and not 3:05; as
//! many scouts lost, worth a third less. No more of the enemy's army was known, its first base was
//! in sight no more of the time, and attacks were seen coming 14 seconds ahead and not 13, which
//! may be chance. Gone over again on two other seeds (2026-12-23), it saw as much more, but won
//! no more matches: 50% of 112, and 49% of 112 with the watchers mended, three points either way
//! each. So it's there for what's seen, and for how it looks, and not for matches won.
//!
//! The enemy's own scouts are left to the guards, near home (`parties`). Sending whoever's
//! quicker after those that only look on from up to fifteen tiles off, tried together with the
//! first watcher always ahead of the army, lost bot v5 matches (43% of 112 against itself with
//! neither, three points either way), and the enemy's scouts were there as much as before: a
//! scout's the quickest there is, as a rule (2026-12-22).

use autorts_sim::terrain::WALK;

use super::jobs::{Need, scouts_wanted};
use super::route::{Going, Way};
use super::*;

const SEC: u64 = TICKS_PER_SECOND as u64;

/// From when a second base of the enemy's is looked for, in seconds. (Drafted decks take
/// theirs from 1:45.)
const BASES_FROM: u64 = 100;
/// Until when the inside of the enemy's first base is worth a scout, in seconds: after that
/// there's an army in it as a rule, and it's looked at from its edge.
const INSIDE_UNTIL: u64 = 240;
/// How much it matters that a place hasn't been seen, in tiles of walking for every ten
/// seconds: the enemy's first main building, where its army stands, its other main buildings, a
/// spot it could take next, one it's less likely to, and the rest of what it has.
const FIRST: i64 = 20;
const ARMY: i64 = 14;
const HALLS: i64 = 12;
const LIKELY: i64 = 12;
const UNLIKELY: i64 = 6;
const REST: i64 = 4;
const INSIDE: i64 = 8;
/// Longer unseen than this, in seconds, is no worse; and it has to be worth so many tiles more
/// than the way there for a scout to set out.
const LONGEST: u64 = 240;
const LEAST: i64 = 20;
/// Where a scout died another keeps so far off, in tiles, for so many seconds.
const GRAVE: i64 = 9;
const MOURNED: u64 = 120;
/// A scout that's driven off this near what it came to see, in tiles, has seen what there is.
const ENOUGH: i64 = 13;
/// What a scout couldn't get a look at is left for so many seconds.
const LEFT: u64 = 45;
/// A scout is worth no more than this part of the army, if anyone is that cheap; and the
/// watchers aren't together.
const PART: u64 = 20;
/// Most watchers at once.
const WATCHERS: usize = 2;
/// Two places this near each other, in tiles, are watched as one.
const SAME: i64 = 12;
/// How long a scout keeps on getting away from what could hit it, and a watcher, in seconds,
/// once that's out of reach. (What passed a watcher's post by may not all have.)
const SHY: u64 = 2;
const WARY: u64 = 5;
/// A watcher doesn't walk back to a post where an enemy that could hit it there was seen in the
/// last so many seconds.
const LINGERS: u64 = 15;
/// A watcher keeps a post for so many seconds at least, once it's there, even if the army has
/// come to stand by it since.
const KEPT: u64 = 60;
/// With no more workers than this at work, none is spared to scout.
const FEW_WORKERS: usize = 3;

/// How one that's out to see something is getting on.
#[derive(Clone, Debug)]
struct Eye {
    /// Where it was a second ago, its health then, and whether it's a worker.
    at: Pos,
    hp: i64,
    worker: bool,
    /// What a scout's on its way to look at.
    look: Option<Look>,
    /// What a watcher watches, and from where.
    post: Option<Post>,
    /// It's getting away from something until then.
    away: u64,
    /// When it last stood at its post, and when it was given it, or first got there.
    stood: u64,
    given: u64,
    got_there: bool,
}

/// A square of the map to look at, the place it's seen from, and when to give it up. For the
/// enemy's first main building it's the building itself that's to be seen, and not the middle of
/// the square it's in: that's what counts as a look at it (`looked_at`), and seen from the edge
/// of a scout's sight the one doesn't mean the other. (Scouts went there and back without it.)
#[derive(Clone, Copy, Debug)]
struct Look {
    square: (i32, i32),
    first: bool,
    from: Pos,
    by: u64,
}

/// A place to watch, and where to stand to see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Post {
    watch: Pos,
    stand: Pos,
}

/// What the scouts' part keeps to itself.
#[derive(Clone, Debug, Default)]
pub(super) struct Lookout {
    /// Those who are out, scouts and watchers.
    who: BTreeMap<u32, Eye>,
    /// Where some have died, and until when that's kept clear of.
    graves: Vec<(Pos, u64)>,
    /// The ways the enemy could come, each from one of this side's bases to the enemy's first,
    /// and when they were last worked out.
    ways_in: Vec<Vec<(i32, i32)>>,
    ways_at: Option<u64>,
    /// When the watchers are next seen to.
    next_watch: u64,
    /// The enemy on its way here: where, how strong, and how far it was from home these last
    /// seconds.
    coming: Option<(Pos, i64)>,
    nearing: Vec<(u64, Pos, i64)>,
    /// Where those last told of were, and when.
    told: Option<(u64, Pos)>,
    /// When half of the enemy's army or more, as far as it's known, was last in sight.
    army_seen: Option<u64>,
    /// Where the one that detects is wanted.
    pub(super) detects_at: Option<Pos>,
}

impl Lookout {
    /// One of them has something else to do.
    pub(super) fn forget(&mut self, id: u32) {
        self.who.remove(&id);
    }

    /// The places to keep clear of besides where the enemy's known to be, and how far.
    pub(super) fn shunned(&self) -> Vec<(Pos, i64)> {
        self.graves.iter().map(|g| (g.0, GRAVE * T)).collect()
    }
}

/// The middle of the main building that would go at a base spot.
fn spot_middle((x, y): (i32, i32)) -> Pos {
    Pos::new((x + 2) * TILE, y * TILE + TILE * 3 / 2)
}

fn middle_of_known(g: &Game, k: &crate::intel::Known) -> Pos {
    let bk = &g.building_kinds[k.kind];
    Pos::new(k.x * TILE + bk.w * TILE / 2, k.y * TILE + bk.h * TILE / 2)
}

fn nearest(places: &[Pos], to: Pos) -> i64 {
    places.iter().map(|p| p.dist(to)).min().unwrap_or(i64::MAX / 4)
}

impl Tactics {
    /// The scouts, the watchers and what detects, once a second, before anybody else is given
    /// a job.
    pub(super) fn run_scouts(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        self.mark_seen(g, intel, tick);
        self.count_the_lost(g, tick);
        self.see_whats_coming(g, intel, tick);
        self.choose_what_detects(g, intel);
        self.send_scouts(g, intel, tick);
        self.post_watchers(g, intel, tick);
        // (One of them works out where to look next in a second.)
        let mut asked = false;
        // (The one that's farthest out first, whatever their numbers.)
        let mut scouts = self.jobs.on(Job::Scout);
        scouts.sort_by_key(|&id| g.world.unit(id).map(|u| (u.pos.dist(intel.enemy_home), intel.frame.key(u.pos))));
        for id in scouts {
            self.scout_on(g, intel, id, tick, &mut asked);
        }
        for id in self.jobs.on(Job::Watch) {
            self.keep_watch(g, intel, id, tick);
        }
        // Workers that were scouts go back to work once they're home.
        let home: Vec<u32> = self.returning.iter().copied().filter(|&id| g.world.unit(id).is_none_or(|u| u.pos.dist(intel.home) < 10 * T || !u.is_moving())).collect();
        for id in home {
            self.returning.remove(&id);
            g.resume_work(id);
        }
        crate::trace::say(|| {
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            let read = |p: Pos| intel.frame.as_read(p, w, h);
            let out: Vec<_> = self.lookout.who.iter().map(|(id, e)| (*id, read(e.at), e.look.map(|l| (read(l.from), l.by)), e.post.map(|p| (read(p.watch), read(p.stand))), e.away, e.stood)).collect();
            format!("player {}'s eyes: {out:?}, keeps clear of {:?}, coming {:?}", self.me, self.lookout.graves.iter().map(|g| (read(g.0), g.1)).collect::<Vec<_>>(), self.lookout.coming.map(|c| (read(c.0), c.1)))
        });
    }

    /// The enemy's army on its way to one of this side's bases, if some of it that matters has
    /// been seen to be: where, and how strong what's been seen of it is. For either kind of
    /// side: a person's has no `safety` to say it (`incoming`).
    pub fn coming(&self) -> Option<(Pos, i64)> {
        self.lookout.coming
    }

    /// When half of the enemy's army or more, as far as it's known, was last in sight at once.
    /// (`looked_at`, which the army's decisions go by, is a look at its first main building:
    /// that's a look at a base, and the army may be anywhere.)
    pub fn army_seen(&self) -> Option<u64> {
        self.lookout.army_seen
    }

    /// Whether a unit is standing watch, or on its way to.
    pub fn stands_watch(&self, id: u32) -> bool {
        self.jobs.of(id) == Some(Job::Watch)
    }

    /// The enemy's main buildings that aren't up yet, or haven't been for long (three quarters
    /// of a minute), as far as they're known: where there are workers and hardly anything to
    /// defend them. The youngest first. (For the raids, and for an attack with a choice.)
    pub fn young_halls(&self, g: &Game, intel: &Intel) -> Vec<Pos> {
        let mut young: Vec<(u64, Pos)> = intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty() && k.ready_at + 45 * SEC > g.world.tick && k.ready_at > 60 * SEC).map(|k| (k.ready_at, middle_of_known(g, k))).collect();
        young.sort_by_key(|&(at, p)| (std::cmp::Reverse(at), intel.frame.key(p)));
        young.into_iter().map(|y| y.1).collect()
    }

    // ---- What's been seen ----

    fn mark_seen(&mut self, g: &Game, intel: &Intel, tick: u64) {
        let squares = self.squares(g);
        let (across, down) = squares.count();
        for cy in 0..down {
            for cx in 0..across {
                if squares.in_sight(g, self.me, (cx, cy)) {
                    self.seen_at.insert((cx, cy), tick);
                }
            }
        }
        let (ex, ey) = intel.tile_of(intel.enemy_home);
        if g.visible(self.me, ex, ey) {
            self.looked_at = Some(tick);
        }
        let there: i64 = intel.seen.iter().filter(|s| !self.kinds[s.kind].worker).map(|s| intel.power[s.kind]).sum();
        if there > 0 && there * 2 >= intel.enemy_power {
            self.lookout.army_seen = Some(tick);
        }
        self.blocked.retain(|_, until| tick < *until);
    }

    /// Those that never came back: where they were last is kept clear of, and the next doesn't
    /// go at once.
    fn count_the_lost(&mut self, g: &Game, tick: u64) {
        self.lookout.graves.retain(|g| tick < g.1);
        let lost: Vec<u32> = self.lookout.who.keys().chain(self.scouts.keys()).copied().filter(|&id| g.world.unit(id).is_none()).collect::<BTreeSet<u32>>().into_iter().collect();
        for id in lost {
            if let Some(e) = self.lookout.who.remove(&id) {
                self.lookout.graves.push((e.at, tick + MOURNED * SEC));
                if e.worker {
                    self.workers_wait = tick + 75 * SEC;
                }
                if e.post.is_some() {
                    self.lookout.next_watch = tick + 40 * SEC;
                }
            }
            if self.scouts.remove(&id).is_some() {
                self.next_scout = self.next_scout.max(tick + (12 + self.rng.below(8)) * SEC);
            }
            self.own_scouts.remove(&id);
            self.scouts_lost += 1;
            self.end_walk((Job::Scout, id));
            self.end_walk((Job::Watch, id));
        }
    }

    /// Finds the enemy's army on its way here (`coming`).
    ///
    /// It's enemy fighters near each other, out of their own bases, seen in the last few
    /// seconds, a quarter of what's known of the enemy's army and an eighth of this side's at
    /// least; and they're nearer this side's bases than theirs, or have been coming nearer.
    ///
    /// Once some are told of it's them, until others are half as strong again, and two thirds of
    /// that strength will do. (Of two lots as strong it was one and the other by turns, thirty
    /// tiles apart, from one second to the next; and one third of them were told of for three
    /// seconds or less: 2026-12-23.)
    fn see_whats_coming(&mut self, g: &Game, intel: &Intel, tick: u64) {
        self.lookout.coming = None;
        let theirs: Vec<Pos> = intel.known.values().map(|k| middle_of_known(g, k)).chain([intel.enemy_home]).collect();
        let halls = self.halls(g);
        let army: Vec<u32> = self.army.iter().copied().collect();
        // (Not whoever an attack of this side's has met on its way.)
        let met = if self.mode == Mode::Attack { self.anchor(g, &army) } else { None };
        let mut out: Vec<(Pos, i64)> = intel
            .roster()
            .filter(|m| m.placed && m.tick + 6 * SEC >= tick && intel.power[m.kind] > 0 && nearest(&theirs, m.pos) > 14 * T && met.is_none_or(|a| a.dist(m.pos) > 14 * T))
            .map(|m| (m.pos, intel.power[m.kind]))
            .collect();
        out.sort_by_key(|o| intel.frame.key(o.0));
        // In groups, each within ten tiles of another of its group.
        let told = self.lookout.told.filter(|t| t.0 + 3 * SEC >= tick);
        let mut best: Option<(i64, i64, (i64, i64), Pos)> = None;
        // (Those told of a moment ago: how near one of them is to where they were, and the rest.)
        let mut same: Option<((i64, (i64, i64)), i64, Pos)> = None;
        while let Some(first) = out.pop() {
            let mut group = vec![first];
            let mut i = 0;
            while i < group.len() {
                let at = group[i].0;
                out.retain(|o| {
                    let near = o.0.dist2(at) <= (10 * T).pow(2);
                    if near {
                        group.push(*o);
                    }
                    !near
                });
                i += 1;
            }
            let strength: i64 = group.iter().map(|o| o.1).sum();
            let Some(middle) = intel.frame.mean(group.iter().map(|o| o.0)) else { continue };
            let at = group.iter().map(|o| o.0).min_by_key(|p| (p.dist(middle), nearest(&halls, *p), intel.frame.key(*p))).unwrap();
            let key = (strength, -nearest(&halls, at), intel.frame.key(at), at);
            if best.is_none_or(|b| (b.0, b.1, b.2) < (key.0, key.1, key.2)) {
                best = Some(key);
            }
            let near = told.and_then(|(_, was)| group.iter().map(|o| (o.0.dist(was), intel.frame.key(o.0))).min()).filter(|n| n.0 < 10 * T);
            if let Some(near) = near
                && same.is_none_or(|s| near < s.0)
            {
                same = Some((near, strength, at));
            }
        }
        self.lookout.nearing.retain(|n| n.0 + 5 * SEC >= tick);
        let Some((most, _, _, there)) = best else { return };
        let same = same.filter(|s| most * 2 <= s.1 * 3);
        let (strength, at) = same.map_or((most, there), |s| (s.1, s.2));
        let far = nearest(&halls, at);
        // (The same lot a few seconds ago, by where it was.)
        let was = self.lookout.nearing.iter().filter(|n| n.0 + 3 * SEC <= tick && n.1.dist(at) < 24 * T).map(|n| n.2).max();
        self.lookout.nearing.push((tick, at, far));
        let mine = power(g, intel, &self.everyone(g));
        let counts = if same.is_some() { strength * 3 / 2 } else { strength };
        if counts * 4 < intel.enemy_power || counts * 8 < mine {
            return;
        }
        if far < nearest(&theirs, at) || was.is_some_and(|w| w >= far + 3 * T) {
            self.lookout.coming = Some((at, strength));
            self.lookout.told = Some((tick, at));
        }
    }

    /// The middles of this side's main buildings, built or going up.
    fn halls(&self, g: &Game) -> Vec<Pos> {
        let halls: Vec<Pos> = g.buildings.iter().filter(|b| b.owner == self.me && !g.building_kinds[b.kind].dropoff.is_empty()).map(|b| g.building_center(b)).collect();
        if halls.is_empty() { vec![self.home] } else { halls }
    }

    // ---- Who goes ----

    /// Whether a unit's in a state to go anywhere by itself.
    fn healthy(g: &Game, kind: usize, f: &Fighter) -> bool {
        f.hp * 10 >= g.max_hp(kind) * 7
    }

    /// The best of those who could go somewhere to see something: whoever is quick for what it
    /// costs (`quick`: a scout), or just cheap, and better still if it flies, climbs or hides.
    /// Worth no more than `most`; with nobody that cheap and `anyway`, somebody of the cheapest.
    fn one_to_look(&self, g: &Game, intel: &Intel, job: Job, to: Pos, quick: bool, most: u64, anyway: bool) -> Option<u32> {
        let able = |u: &autorts_sim::world::Unit, f: &Fighter| self.kinds[u.kind].fighter && self.kinds[u.kind].mobile && Tactics::healthy(g, u.kind, f);
        let mut kinds: BTreeSet<usize> = g.world.units.iter().filter(|u| u.owner == self.me && !u.hidden && self.jobs.of(u.id).is_none()).filter(|u| g.fighter(u.id).is_some_and(|f| able(u, f))).map(|u| u.kind).collect();
        let cheapest = kinds.iter().map(|&k| worth(g, k) as u64).min()?;
        let most = if anyway { most.max(cheapest * 5 / 4) } else { most };
        kinds.retain(|&k| worth(g, k) as u64 <= most);
        let fits = |k: usize| {
            let speed = g.world.kinds[k].speed as i64;
            let ways = if g.combat_kinds[k].flies { 6 } else if g.world.kinds[k].mask != WALK { 5 } else { 4 };
            let hides = if Tactics::veils(g, k) { 2 } else { 1 };
            (if quick { speed * speed / 100 } else { 10_000 }) * ways * hides * 100 / (worth(g, k) as i64 + 50)
        };
        let mut kinds: Vec<usize> = kinds.into_iter().collect();
        kinds.sort_by_key(|&k| (std::cmp::Reverse(fits(k)), k));
        kinds.into_iter().find_map(|k| {
            let need = Need { to, within: 180, strength: i64::MAX, count: 1 };
            self.who_could(g, intel, job, &need, |u, f| u.kind == k && able(u, f)).first().copied()
        })
    }

    /// What this side's fighters are worth.
    fn army_worth(&self, g: &Game) -> u64 {
        self.everyone(g).into_iter().filter_map(|id| g.world.unit(id)).map(|u| worth(g, u.kind) as u64).sum()
    }

    /// Keeps a scout out all the time, or two: a worker to begin with, and fighters once there
    /// are a few.
    fn send_scouts(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        if !self.sends_scouts() || tick < self.next_scout {
            return;
        }
        self.next_scout = tick + 3 * SEC;
        // (Not while the base is under an attack that takes the whole army.)
        let everyone = self.everyone(g);
        if self.army_threat(intel).is_some_and(|t| t.1 * 2 >= power(g, intel, &everyone)) {
            return;
        }
        let fighters = everyone.iter().filter(|&&id| !self.is_scout(id)).count();
        // (A worker that's been scouting goes back to work when a fighter can.)
        let few = if self.scouting { 6 } else { 2 };
        let relieve = self.own_scouts.iter().copied().find(|&id| fighters >= few && self.scouts.contains_key(&id) && g.world.unit(id).is_some_and(|u| self.kinds[u.kind].worker));
        let out = self.scouts.len();
        if out >= scouts_wanted(fighters) && relieve.is_none() {
            return;
        }
        let pick = if fighters >= few {
            let mut most = self.army_worth(g) / PART;
            if let Some(old) = relieve {
                self.take_off(&[old]);
                order_to(g, (self.level, self.home), &[old], intel.home, false);
                self.returning.insert(old);
                most = most.max(1);
            }
            self.one_to_look(g, intel, Job::Scout, intel.enemy_home, true, most, out == 0 || relieve.is_some())
        } else if out == 0 && self.scouting && tick >= self.workers_wait {
            let need = Need { to: intel.enemy_home, within: 180, strength: i64::MAX, count: 1 };
            let works = |id: u32| g.jobs.contains_key(&id) && matches!(g.tasks.get(&id), Some(Task::Gather { .. }));
            // (Nor from under an attack: a side with no fighters left has no army to answer one,
            // and sent its last workers out to scout one after another as its base fell:
            // 2026-12-23.)
            if !self.parties.workers.is_empty() || g.world.units.iter().filter(|u| u.owner == self.me && works(u.id)).count() <= FEW_WORKERS {
                return;
            }
            self.who_could(g, intel, Job::Scout, &need, |u, f| self.kinds[u.kind].worker && works(u.id) && Tactics::healthy(g, u.kind, f)).first().copied()
        } else {
            None
        };
        if let Some(id) = pick
            && self.make_scout(g, intel, id).is_ok()
        {
            self.own_scouts.insert(id);
        }
    }

    /// How far one that's out keeps from an enemy that could hit it: that one's range and a
    /// little, and more if it could catch it. (The way it walks keeps farther off than that:
    /// `route`.) Workers don't count.
    fn shies_at(&self, g: &Game, kind: usize, enemy: usize) -> Option<i64> {
        let flies = g.combat_kinds[kind].flies;
        let range = g.combat_kinds[enemy].attacks.iter().filter(|a| a.hits(flies)).map(|a| a.range).max().filter(|_| !self.kinds[enemy].worker)?;
        let catches = g.world.kinds[enemy].speed as i64 * 100 > g.world.kinds[kind].speed as i64 * 95;
        Some(range + if catches { 4 * T } else { 3 * T / 2 })
    }

    /// What could hit one that's out, of what's in sight now, and from how far it gets away.
    fn fears(&self, g: &Game, intel: &Intel, kind: usize) -> Vec<(Pos, i64)> {
        let flies = g.combat_kinds[kind].flies;
        let reach = |attacks: &[autorts_sim::combat::AttackRules]| attacks.iter().filter(|a| a.hits(flies)).map(|a| a.range).max();
        let units = intel.seen.iter().filter_map(|s| Some((s.pos, self.shies_at(g, kind, s.kind)?)));
        let towers = intel.known.values().filter_map(|k| Some((middle_of_known(g, k), reach(&g.building_combat[k.kind].attacks)? + T)));
        units.chain(towers).collect()
    }

    /// Whether an enemy seen a moment ago could hit one that stood at a place, from where that
    /// enemy was then.
    fn held(&self, g: &Game, intel: &Intel, kind: usize, at: Pos, tick: u64) -> bool {
        intel.roster().filter(|m| m.placed && m.tick + LINGERS * SEC >= tick).any(|m| self.shies_at(g, kind, m.kind).is_some_and(|r| m.pos.dist(at) < r))
    }

    /// A few tiles off to where what could hit it can't, or as far from it as can be; of places
    /// as good, the one nearest `toward`.
    fn aside(&self, g: &Game, intel: &Intel, pos: Pos, kind: usize, foes: &[(Pos, i64)], toward: Pos) -> Option<Pos> {
        // (The same sixteen ways for both sides, whichever way each reads the map.)
        const WAYS: [(i32, i32); 4] = [(6, 0), (5, 2), (4, 4), (2, 5)];
        let layer = &g.world.layers[g.world.kinds[kind].layer];
        let (w, h) = (layer.w * TILE, layer.h * TILE);
        let mut to: Vec<Pos> = Vec::new();
        for (a, b) in WAYS {
            for (sx, sy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                for (x, y) in [(a * sx, b * sy), (b * sx, a * sy)] {
                    // (Shorter where a wall's in the way.)
                    let far = [2, 1].into_iter().map(|n| Pos::new(pos.x + x * TILE * n / 2, pos.y + y * TILE * n / 2)).find(|p| p.x > TILE && p.y > TILE && p.x < w - TILE && p.y < h - TILE && layer.line_open(pos, *p));
                    to.extend(far);
                }
            }
        }
        let clear = |p: Pos| foes.iter().map(|(at, r)| at.dist(p) - r).min().unwrap_or(0).min(0);
        to.into_iter().max_by_key(|&p| (clear(p) * 3 - p.dist(toward), intel.frame.key(p)))
    }

    /// Gets one that's out away from whatever could hit it, if anything could, or did, and keeps
    /// it away for so many seconds after. Whether that's what it's doing now.
    fn gets_away(&mut self, g: &mut Game, intel: &Intel, id: u32, e: &mut Eye, keeps: u64, tick: u64) -> bool {
        let Some((pos, kind)) = g.world.unit(id).map(|u| (u.pos, u.kind)) else { return false };
        let hp = g.fighter(id).map_or(0, |f| f.hp);
        let hurt = hp < e.hp;
        (e.at, e.hp) = (pos, hp);
        let foes = self.fears(g, intel, kind);
        if !hurt && !foes.iter().any(|(at, r)| at.dist(pos) < *r) {
            return tick < e.away;
        }
        e.away = tick + keeps * SEC;
        if let Some(to) = self.aside(g, intel, pos, kind, &foes, intel.home) {
            order_to(g, (self.level, self.home), &[id], to, false);
        }
        true
    }

    /// An eye as it sets out.
    fn sets_out(&self, g: &Game, id: u32, post: Option<Post>, tick: u64) -> Eye {
        let (at, kind) = g.world.unit(id).map_or((self.home, 0), |u| (u.pos, u.kind));
        Eye { at, hp: g.fighter(id).map_or(0, |f| f.hp), worker: self.kinds[kind].worker, look: None, post, away: 0, stood: tick, given: tick, got_there: false }
    }

    /// One that's stopped being any use out there goes home: the army's again, or back to work.
    pub(super) fn sent_home(&mut self, g: &mut Game, intel: &Intel, id: u32) {
        self.take_off(&[id]);
        order_to(g, (self.level, self.home), &[id], intel.home, false);
        // (A hurt one's the army's only once it's there: it was ordered back into the fight it
        // had just left within the second, and nine in ten were dead a quarter of a minute on:
        // 2026-12-23.)
        if g.world.unit(id).zip(g.fighter(id)).is_some_and(|(u, f)| self.kinds[u.kind].fighter && f.hp * 2 < g.max_hp(u.kind)) {
            self.put_on(g, intel, super::raids::HURT_ONES, &[id]);
        }
        if g.world.unit(id).is_some_and(|u| !self.kinds[u.kind].fighter) {
            self.returning.insert(id);
        }
    }

    // ---- Scouts ----

    /// One scout's second.
    fn scout_on(&mut self, g: &mut Game, intel: &Intel, id: u32, tick: u64, asked: &mut bool) {
        let Some((pos, kind)) = g.world.unit(id).map(|u| (u.pos, u.kind)) else { return };
        // Given work again by an order (a job from the player, a building to put up): the
        // order stands, and no other worker is sent for a while.
        if g.tasks.contains_key(&id) {
            self.take_off(&[id]);
            self.workers_wait = tick + RECALLED * SEC;
            return;
        }
        let mut e = self.lookout.who.remove(&id).unwrap_or_else(|| self.sets_out(g, id, None, tick));
        let who = (Job::Scout, id);
        // (One the player sent stays out however hurt it is: it's theirs to spend. And one that
        // turns out to be boxed in at home is no scout.)
        if self.own_scouts.contains(&id) && (self.stuck.contains(&id) || g.fighter(id).is_some_and(|f| f.hp * 2 < g.max_hp(kind))) {
            self.sent_home(g, intel, id);
            self.next_scout = self.next_scout.max(tick + 5 * SEC);
            return;
        }
        if self.gets_away(g, intel, id, &mut e, SHY, tick) {
            if let Some(l) = e.look.take() {
                // (Driven off by what stands there, it's seen what stands there.)
                if !l.first && self.squares(g).middle(l.square).dist(pos) < ENOUGH * T {
                    self.seen_at.insert(l.square, tick);
                } else {
                    self.blocked.insert(l.square, tick + LEFT * SEC);
                }
                self.end_walk(who);
            }
            self.lookout.who.insert(id, e);
            return;
        }
        if let Some(l) = e.look {
            let seen = if l.first { self.looked_at == Some(tick) } else { self.seen_at.get(&l.square) == Some(&tick) };
            let going = if seen { Going::There } else { self.walk_to(g, intel, who, &[id], l.from, None) };
            let over = tick >= l.by || going == Going::NoWay;
            if going == Going::There && (seen || !l.first) {
                // (Where it should be in sight from, and it isn't: that's as good a look as
                // there is.)
                self.seen_at.insert(l.square, tick);
            } else if over || going == Going::There {
                self.blocked.insert(l.square, tick + LEFT * SEC);
            }
            if going == Going::There || over {
                e.look = None;
                self.end_walk(who);
            }
        }
        if e.look.is_none() && !*asked {
            *asked = true;
            if let Some((l, first)) = self.next_look(g, intel, id, pos, kind, tick) {
                // (Off at once: its way's worked out by the next second.)
                self.end_walk(who);
                self.walk_to(g, intel, who, &[id], l.from, None);
                order_to(g, (self.level, self.home), &[id], first, false);
                e.look = Some(l);
            } else if let Some(door) = self.door(g, intel, kind)
                && !self.jobs.on(Job::Scout).iter().filter(|o| **o != id).filter_map(|o| g.world.unit(*o)).any(|o| (o.pos.dist(door), intel.frame.key(o.pos)) < (pos.dist(door), intel.frame.key(pos)))
            {
                // Nothing's gone stale: it watches the enemy's way out, where an army setting
                // off is seen, and so is what's made. (One of them does. The other stays where
                // it is.)
                self.stand_at(g, intel, who, door);
            }
        }
        self.lookout.who.insert(id, e);
    }

    /// Walks one to a place and has it stand there.
    fn stand_at(&mut self, g: &mut Game, intel: &Intel, who: (Job, u32), at: Pos) -> Going {
        let id = who.1;
        let going = self.walk_to(g, intel, who, &[id], at, None);
        if going == Going::There && !matches!(g.fighter(id).map(|f| &f.order), Some(Order::Hold)) && g.world.unit(id).is_some_and(|u| !u.is_moving()) {
            g.order_hold(&[id]);
        }
        going
    }

    /// How much each square of the map is worth seeing (`Squares`): see the numbers above.
    fn worth_a_look(&self, g: &Game, intel: &Intel, tick: u64) -> BTreeMap<(i32, i32), i64> {
        let squares = self.squares(g);
        let mut out: BTreeMap<(i32, i32), i64> = BTreeMap::new();
        let mut raise = |cells: Vec<(i32, i32)>, value: i64| {
            for c in cells {
                let v = out.entry(c).or_default();
                *v = (*v).max(value);
            }
        };
        raise(squares.about(intel.enemy_home, 9), if tick < INSIDE_UNTIL * SEC { INSIDE } else { REST });
        raise(squares.at(intel.enemy_home), FIRST);
        // (Not while it's been seen a moment ago, there or elsewhere.)
        if self.lookout.army_seen.is_none_or(|t| tick > t + 30 * SEC) {
            raise(squares.at(self.their_post(g, intel)), ARMY);
        }
        for k in intel.known.values() {
            raise(squares.at(middle_of_known(g, k)), if g.building_kinds[k.kind].dropoff.is_empty() { REST } else { HALLS });
        }
        if tick >= BASES_FROM * SEC {
            for (spot, likely) in self.free_spots(g, intel) {
                let cells = squares.at(spot);
                // (One nobody has looked at yet counts as much, wherever it is. Henry, 2026-12-23:
                // "it would be nice for it to scout out expansion locations". Of 137 open spots 50
                // hadn't been seen by five minutes without it, and 35 of 134 with. It won 51% of 84
                // matches against itself without, two and a half points either way.)
                let new = !cells.iter().any(|c| self.seen_at.contains_key(c));
                raise(cells, if likely || new { LIKELY } else { UNLIKELY });
            }
        }
        // (Not what this side's buildings see anyway.)
        out.retain(|&c, _| !g.buildings.iter().any(|b| b.owner == self.me && g.building_center(b).dist(squares.middle(c)) < 8 * T));
        out
    }

    /// Where the enemy's army stands, most likely: where most of what's known of it was last
    /// seen, if that's not where it was seen going by, and else as far out of its base as this
    /// side's would (`rally`).
    fn their_post(&self, g: &Game, intel: &Intel) -> Pos {
        let theirs: Vec<Pos> = intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty()).map(|k| middle_of_known(g, k)).chain([intel.enemy_home]).collect();
        let mut at: Vec<(Pos, i64)> = intel.roster().filter(|m| m.placed && nearest(&theirs, m.pos) < 26 * T).map(|m| (m.pos, intel.power[m.kind])).collect();
        at.sort_by_key(|m| intel.frame.key(m.0));
        let about = |p: Pos| at.iter().filter(|m| m.0.dist(p) < 8 * T).map(|m| m.1).sum::<i64>();
        let most = at.iter().map(|m| (about(m.0), m.0)).max_by_key(|&(n, p)| (n, -p.dist(intel.enemy_home), intel.frame.key(p)));
        if let Some((n, p)) = most
            && n * 3 > intel.enemy_power
        {
            return p;
        }
        let out = &self.paths4.1;
        let i = (16 + 8 * (theirs.len() as i64 - 2).max(0) as usize).min(out.len() / 3).min(out.len().saturating_sub(1));
        out.get(i).map_or(intel.enemy_home, |t| Pos::tile_center(t.0, t.1))
    }

    /// The spots for a base that nobody's known to have, and whether the enemy's likelier to
    /// take each than this side is: it's nearer one of the enemy's than one of this side's.
    fn free_spots(&self, g: &Game, intel: &Intel) -> Vec<(Pos, bool)> {
        let theirs: Vec<Pos> = intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty()).map(|k| middle_of_known(g, k)).chain([intel.enemy_home]).collect();
        let mine = self.halls(g);
        g.base_spots().into_iter().map(spot_middle).filter(|p| nearest(&theirs, *p) > 8 * T && nearest(&mine, *p) > 8 * T).map(|p| (p, nearest(&theirs, p) <= nearest(&mine, p))).collect()
    }

    /// Whether a unit of a kind that stands on a tile sees all of some others: they're near
    /// enough, and no higher than it is.
    fn sees_from(&self, g: &Game, kind: usize, (x, y): (i32, i32), what: &[(i32, i32)]) -> bool {
        let height = |x: i32, y: i32| g.heights[(y.clamp(0, g.world.map.height() as i32 - 1) * g.world.map.width() as i32 + x.clamp(0, g.world.map.width() as i32 - 1)) as usize];
        let up = if g.combat_kinds[kind].flies { 3 } else { height(x, y) };
        let sight = g.sight(self.me, kind) - T / 2;
        what.iter().all(|&(a, b)| height(a, b) <= up && Pos::tile_center(a, b).dist(Pos::tile_center(x, y)) <= sight)
    }

    /// What a scout looks at next: the square that's worth most, for how long it's gone unseen,
    /// over the way to where it can be seen from. With it, a place a little way along to be off
    /// to. `None` with nothing worth the walk.
    #[allow(clippy::too_many_arguments)]
    fn next_look(&self, g: &Game, intel: &Intel, id: u32, pos: Pos, kind: usize, tick: u64) -> Option<(Look, Pos)> {
        let squares = self.squares(g);
        let layer = &g.world.layers[g.world.kinds[kind].layer];
        let taken: Vec<(i32, i32)> = self.lookout.who.iter().filter(|(o, _)| **o != id).filter_map(|(_, e)| e.look).map(|l| l.square).collect();
        let far = Pos::new(layer.w * TILE / 2, layer.h * TILE / 2);
        // The best each could come to, if the way there were straight and clear, the most first:
        // no more of them have their ways looked at than could still beat the best so far. (Every
        // one's way took 4 ms on some seconds, and as much as 16.)
        let halls = squares.at(intel.enemy_home);
        let mut could: Vec<(i64, (i64, i64), (i32, i32), i64)> = self
            .worth_a_look(g, intel, tick)
            .into_iter()
            .filter(|(c, _)| !self.blocked.contains_key(c) && !taken.iter().any(|t| (t.0 - c.0).abs() <= 1 && (t.1 - c.1).abs() <= 1))
            .map(|(c, value)| {
                let last = if halls.contains(&c) { self.looked_at.as_ref() } else { self.seen_at.get(&c) };
                let worth = last.map_or(LONGEST, |&t| ((tick - t) / SEC).min(LONGEST)) as i64 * value;
                let middle = squares.middle(c);
                let least = (middle.dist(pos) - g.sight(self.me, kind) - LOOK as i64 * T).max(0) * 10 / T;
                (worth - least, intel.frame.key(middle), c, worth)
            })
            .filter(|o| o.0 > LEAST * 10)
            .collect();
        if could.is_empty() {
            return None;
        }
        could.sort_by_key(|o| (std::cmp::Reverse(o.0), o.1));
        // (The ways from everywhere to where it is: walked the other way round they're as far.)
        let chart = Way::for_a_scout(g, intel, kind, pos, &self.lookout.shunned());
        let here = layer.open_near_of(pos, &[], Some(self.home)).map(|t| layer.ground(t.0, t.1))?;
        let mut best: Option<((i64, i64, i64, (i64, i64)), Look, Pos)> = None;
        for (most, _, c, worth) in could {
            if best.as_ref().is_some_and(|b| most < b.0.0) {
                break;
            }
            let middle = squares.middle(c);
            let Some(tile) = layer.open_near_of(middle, &[pos], Some(self.home)).filter(|t| layer.ground(t.0, t.1) == here) else { continue };
            // The way there, and the first place on it that it's seen from.
            let first = halls.contains(&c);
            let what = if first { vec![intel.tile_of(intel.enemy_home)] } else { squares.middle_tiles(c) };
            let way = chart.tiles(g, intel, Pos::tile_center(tile.0, tile.1), usize::MAX);
            let last = (0..way.len()).take_while(|&i| self.sees_from(g, kind, way[i], &what)).last().unwrap_or(0);
            let Some(&from) = way.get(last) else { continue };
            let from = Pos::tile_center(from.0, from.1);
            let Some(cost) = chart.cost(g, intel, from) else { continue };
            let score = worth - cost as i64;
            let key = (score, -middle.dist(intel.enemy_home), -middle.dist(far), intel.frame.key(middle));
            if score > LEAST * 10 && best.as_ref().is_none_or(|b| b.0 < key) {
                let on = way[last..].iter().rev().nth(10).map_or(from, |t| Pos::tile_center(t.0, t.1));
                let takes = cost as u64 * T as u64 / 10 / (g.world.kinds[kind].speed as u64).max(1);
                best = Some((key, Look { square: c, first, from, by: tick + takes * 3 / 2 + 10 * SEC }, on));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Where to stand to see who comes out of the enemy's front door: beside the enemy's own
    /// way out, past its outermost base on that way.
    fn door(&self, g: &Game, intel: &Intel, kind: usize) -> Option<Pos> {
        let theirs: Vec<Pos> = intel.known.values().map(|k| middle_of_known(g, k)).chain([intel.enemy_home]).collect();
        let out = &self.paths4.1;
        let past = |t: &&(i32, i32)| nearest(&theirs, Pos::tile_center(t.0, t.1)) > 17 * T;
        let door = out.iter().take(out.len() * 6 / 10).find(past).or(out.get(out.len() / 2))?;
        self.stand_by(g, intel, kind, Pos::tile_center(door.0, door.1), 0)
    }

    // ---- Watchers ----

    /// The ways the enemy could come to each of this side's bases: the shortest to each, and to
    /// the first the next shortest that goes some other way, if it isn't much longer. Each from
    /// this side's end.
    fn find_ways_in(&mut self, g: &Game, intel: &Intel, tick: u64) {
        if self.lookout.ways_at.is_some_and(|t| tick < t + 60 * SEC) {
            return;
        }
        self.lookout.ways_at = Some(tick);
        let Some(n) = g.world.layers.iter().position(|l| l.mask == WALK && l.clear == 0) else { return };
        let (w, h) = (g.world.layers[n].w, g.world.layers[n].h);
        let plain = Way::over(g, n, intel.enemy_home, vec![0; (w * h) as usize], intel.home);
        let mut halls = self.halls(g);
        halls.sort_by_key(|p| (p.dist(intel.home), intel.frame.key(*p)));
        let mut ways: Vec<Vec<(i32, i32)>> = halls.iter().map(|p| plain.tiles(g, intel, *p, usize::MAX)).filter(|w| w.len() > 30).collect();
        if let Some(first) = ways.first().cloned() {
            // (Walked again with the middle of the first way made six times as far.)
            let mut danger = vec![0u32; (w * h) as usize];
            for &(x, y) in &first[first.len() / 5..first.len() * 4 / 5] {
                for dy in -9..=9 {
                    for dx in -9..=9 {
                        let (tx, ty) = (x + dx, y + dy);
                        if tx >= 0 && ty >= 0 && tx < w && ty < h && dx * dx + dy * dy <= 81 {
                            danger[(ty * w + tx) as usize] = 50;
                        }
                    }
                }
            }
            let round = Way::over(g, n, intel.enemy_home, danger, intel.home).tiles(g, intel, halls[0], usize::MAX);
            let apart = round.get(round.len() / 2).is_some_and(|&(x, y)| first.iter().all(|&(a, b)| (a - x).pow(2) + (b - y).pow(2) > 14 * 14));
            if apart && round.len() * 10 <= first.len() * 17 {
                ways.insert(1, round);
            }
        }
        self.lookout.ways_in = ways;
    }

    /// What's worth a watcher, the most wanted first: a way to this side's bases that the army
    /// isn't on, where it's still some way from them; the spot the enemy's likeliest to build
    /// at next; and any other such way.
    fn posts(&self, g: &Game, intel: &Intel) -> Vec<(Pos, i64)> {
        let mine: Vec<Pos> = g.buildings.iter().filter(|b| b.owner == self.me).map(|b| g.building_center(b)).collect();
        let theirs: Vec<Pos> = intel.known.values().map(|k| middle_of_known(g, k)).chain([intel.enemy_home]).collect();
        let army = self.post_at(g);
        let mut ways: Vec<(i64, Pos)> = Vec::new();
        let mut ahead: Option<Pos> = None;
        for way in &self.lookout.ways_in {
            let at = |i: usize| Pos::tile_center(way[i].0, way[i].1);
            // (A third of the way out, or farther if it's still at its bases there.)
            let half = way.len() * 11 / 20;
            let i = (way.len() / 3..half).find(|&i| nearest(&mine, at(i)) > 13 * T).unwrap_or(half);
            let watch = at(i);
            // (The army's on it if the way passes it, on from there or farther out: its post is
            // half way over as often as not.)
            let (off, by) = (0..way.len()).map(|i| (at(i).dist(army), i)).min().unwrap_or((0, 0));
            if off > 11 * T && nearest(&theirs, watch) > 18 * T && ways.iter().all(|w| w.1.dist(watch) > SAME * T) {
                ways.push((off, watch));
            } else if off <= 11 * T && ahead.is_none() {
                // The army's own way: from there it sees who's a few seconds off, and somebody
                // farther on (half way across, or beyond the army if it's there itself) who's a
                // good deal farther.
                ahead = ((way.len() * 9 / 20).max(by)..way.len() * 4 / 5).map(at).find(|p| p.dist(army) > 14 * T && nearest(&theirs, *p) > 18 * T);
            }
        }
        ways.sort_by_key(|&(off, p)| (std::cmp::Reverse(off), p.dist(intel.home), intel.frame.key(p)));
        let ways = ways.into_iter().map(|w| (w.1, 0));
        // (Nearest its bases and farthest from this side's, but not behind them: whoever's sent
        // to watch there has to get past. Off to one side of where the building would stand.)
        let across = intel.home.dist(intel.enemy_home);
        let next = self
            .free_spots(g, intel)
            .into_iter()
            .filter(|&(p, likely)| likely && nearest(&theirs, p) > 15 * T && p.dist(intel.home) < across)
            .map(|s| s.0)
            .min_by_key(|p| (nearest(&theirs, *p) - nearest(&mine, *p) / 3, intel.frame.key(*p)))
            .map(|p| (p, 4 * T));
        let mut out: Vec<(Pos, i64)> = Vec::new();
        for p in ways.clone().take(1).chain(ahead.map(|p| (p, 0))).chain(next).chain(ways.skip(1)) {
            if out.iter().all(|o| o.0.dist(p.0) > SAME * T) {
                out.push(p);
            }
        }
        out
    }

    /// Where a unit of a kind stands to watch a place, no nearer it than `off`: high ground if
    /// there is any it can get to, or for a flier what nobody walks on; to the side of the ways
    /// in; and else as near as may be. `None` with nowhere to see it from.
    fn stand_by(&self, g: &Game, intel: &Intel, kind: usize, watch: Pos, off: i64) -> Option<Pos> {
        let layer = &g.world.layers[g.world.kinds[kind].layer];
        let walk = g.world.layers.iter().find(|l| l.mask == WALK && l.clear == 0)?;
        let flies = g.combat_kinds[kind].flies;
        let home = layer.open_near_of(intel.home, &[], Some(intel.home))?;
        let ground = layer.ground(home.0, home.1);
        let (wx, wy) = intel.tile_of(watch);
        let r = ((g.sight(self.me, kind) - T) / T).clamp(3, 8) as i32;
        let theirs: Vec<Pos> = intel.known.values().map(|k| middle_of_known(g, k)).collect();
        let by: Vec<(i32, i32)> = self.lookout.ways_in.iter().flatten().chain(&self.paths4.1).copied().filter(|&(x, y)| (x - wx).abs() <= r + 5 && (y - wy).abs() <= r + 5).collect();
        let level = |x: i32, y: i32| g.heights[(y * layer.w + x) as usize];
        let mut best = None;
        for y in (wy - r).max(1)..=(wy + r).min(layer.h - 2) {
            for x in (wx - r).max(1)..=(wx + r).min(layer.w - 2) {
                let p = Pos::tile_center(x, y);
                if !layer.open(x, y) || layer.ground(x, y) != ground || p.dist(watch) < off || !self.sees_from(g, kind, (x, y), &[(wx, wy)]) || nearest(&theirs, p) < 9 * T {
                    continue;
                }
                let aside = by.iter().map(|&(a, b)| (a - x).pow(2) + (b - y).pow(2)).min().unwrap_or(25).min(25) as i64;
                let above = if flies { !walk.open(x, y) } else { level(x, y) == 2 && level(wx, wy) < 2 };
                let key = (above as i64 * 40 + aside * 2 - p.dist(watch) * 4 / T, -p.dist(intel.home), intel.frame.key(p));
                if best.is_none_or(|b: (_, Pos)| b.0 < key) {
                    best = Some((key, p));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Sees to it that what's worth watching is watched, every few seconds, by as many as the
    /// army can spare.
    fn post_watchers(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        if !self.sends_scouts() || tick < self.lookout.next_watch {
            return;
        }
        self.lookout.next_watch = tick + 5 * SEC;
        let most = self.army_worth(g) / PART;
        let mut on = self.jobs.on(Job::Watch);
        // (The nearest home first, and whoever's farthest is the first to be called back.)
        on.sort_by_key(|&id| g.world.unit(id).map(|u| (u.pos.dist(intel.home), intel.frame.key(u.pos))));
        let cost = |g: &Game, ids: &[u32]| ids.iter().filter_map(|&id| g.world.unit(id)).map(|u| worth(g, u.kind) as u64).sum::<u64>();
        // (Once they're out they stay while the army's half of what it was.)
        while cost(g, &on) > most * 2 {
            let id = on.pop().unwrap();
            self.sent_home(g, intel, id);
        }
        if most < 40 && on.is_empty() {
            return;
        }
        self.find_ways_in(g, intel, tick);
        let mut posts = self.posts(g, intel);
        // Whoever's at one of them, or near enough, stays there, however much another's wanted;
        // the rest go to what's left, or home. (Only the first two of them counted, and which
        // those are goes by where the army stands: as it turned from one side of the base to the
        // other a watcher walked across the map and back, four times in two minutes:
        // 2026-12-23.)
        let watched = |s: &Self, id: u32| s.lookout.who.get(&id).and_then(|e| e.post).map(|p| p.watch);
        let mut free = Vec::new();
        for id in on.clone() {
            let near = watched(self, id).and_then(|w| posts.iter().position(|p| p.0.dist(w) <= SAME * T));
            match near {
                Some(i) => {
                    posts.remove(i);
                }
                None if self.lookout.who.get(&id).is_some_and(|e| tick < e.given + KEPT * SEC) => {}
                None => free.push(id),
            }
        }
        for id in free {
            let kind = g.world.unit(id).map_or(0, |u| u.kind);
            let post = posts.first().and_then(|&(watch, off)| Some(Post { watch, stand: self.stand_by(g, intel, kind, watch, off)? }));
            match (post, self.lookout.who.get_mut(&id)) {
                (Some(post), Some(e)) => {
                    posts.remove(0);
                    (e.post, e.stood, e.given, e.got_there) = (Some(post), tick, tick, false);
                    self.end_walk((Job::Watch, id));
                }
                _ => {
                    self.sent_home(g, intel, id);
                    on.retain(|o| *o != id);
                }
            }
        }
        // (Nobody's sent off with an attack on the base.)
        if self.parties.army.is_some() || on.len() >= WATCHERS {
            return;
        }
        let Some(&(watch, off)) = posts.first() else { return };
        let Some(id) = self.one_to_look(g, intel, Job::Watch, watch, false, most.saturating_sub(cost(g, &on)), false) else { return };
        let kind = g.world.unit(id).map_or(0, |u| u.kind);
        let Some(stand) = self.stand_by(g, intel, kind, watch, off) else { return };
        self.put_on(g, intel, Job::Watch, &[id]);
        let e = self.sets_out(g, id, Some(Post { watch, stand }), tick);
        self.lookout.who.insert(id, e);
    }

    /// One watcher's second: to its post and stand there, or out of the way of what could kill
    /// it, and back once that's gone.
    fn keep_watch(&mut self, g: &mut Game, intel: &Intel, id: u32, tick: u64) {
        let Some(kind) = g.world.unit(id).map(|u| u.kind) else { return };
        let Some(mut e) = self.lookout.who.remove(&id) else {
            self.take_off(&[id]);
            return;
        };
        let who = (Job::Watch, id);
        let hurt = g.fighter(id).is_some_and(|f| f.hp * 2 < g.max_hp(kind));
        // (Kept from it for most of a minute, it's no use as a watcher.)
        if hurt || e.post.is_none() || tick > e.stood + 50 * SEC {
            self.sent_home(g, intel, id);
            self.lookout.next_watch = self.lookout.next_watch.max(tick + 30 * SEC);
            return;
        }
        if self.gets_away(g, intel, id, &mut e, WARY, tick) {
            self.end_walk(who);
        } else if let Some(post) = e.post {
            let there = g.world.unit(id).is_some_and(|u| u.pos.dist(post.stand) < 2 * T);
            if !there && self.held(g, intel, kind, post.stand, tick) {
                // (It waits where it is till they've gone, and not to and fro.)
                self.end_walk(who);
            } else if self.stand_at(g, intel, who, post.stand) == Going::There {
                e.stood = tick;
                if !e.got_there {
                    (e.given, e.got_there) = (tick, true);
                }
            }
        }
        self.lookout.who.insert(id, e);
    }

    // ---- What detects ----

    /// Once the enemy has, or could have, something that hides, one unit that detects is set
    /// aside to stay by the army: the cheapest kind of them, and of those the nearest the army.
    /// (So a scout or a raider's only made of one that detects if there's another.)
    fn choose_what_detects(&mut self, g: &Game, intel: &Intel) {
        let on = self.jobs.on(Job::Detect);
        if !(intel.seen_invisible || intel.hiders_possible) {
            self.take_off(&on);
            return;
        }
        // (A fighter with no army left to go with is the army itself: as what detects it would
        // never attack again.)
        let alone = |id: u32| g.world.unit(id).is_some_and(|u| self.kinds[u.kind].fighter) && self.army.iter().all(|&a| a == id);
        if !on.is_empty() {
            if on.iter().any(|&id| alone(id)) {
                self.take_off(&on);
            }
            return;
        }
        let detects = |k: usize| self.kinds[k].detects && self.kinds[k].mobile && !self.kinds[k].worker;
        let mut kinds: Vec<usize> = g.world.units.iter().filter(|u| u.owner == self.me && !u.hidden && detects(u.kind)).map(|u| u.kind).collect::<BTreeSet<usize>>().into_iter().collect();
        if kinds.is_empty() {
            return;
        }
        // (One with no attack goes with the army anyway: `support`.)
        kinds.sort_by_key(|&k| (!self.kinds[k].support, worth(g, k), k));
        let army: Vec<u32> = self.army.iter().copied().collect();
        let to = self.anchor(g, &army).unwrap_or(self.objective);
        let need = Need { to, within: 120, strength: i64::MAX, count: 1 };
        let one = kinds.into_iter().find_map(|k| self.who_could(g, intel, Job::Detect, &need, |u, _| u.kind == k && !alone(u.id)).first().copied());
        if let Some(id) = one {
            self.put_on(g, intel, Job::Detect, &[id]);
        }
    }

    /// Keeps the one that detects by the army, wherever that's got to: once a second. Its place
    /// is where those with no attack stand, a little behind the army's middle (`behind`).
    pub(super) fn follow_the_army(&mut self, g: &mut Game, spot: Pos) {
        self.lookout.detects_at = Some(spot);
        for id in self.jobs.on(Job::Detect) {
            let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { continue };
            // (One with no attack is `support`'s to send.)
            if self.kinds[u.kind].support {
                continue;
            }
            if self.pulled.contains_key(&id) || self.mending.contains(&id) || f.morph.is_some() || matches!(f.order, Order::Cast { .. }) {
                continue;
            }
            // (It fights from there, and what draws it out from behind the others doesn't draw
            // it far.)
            let far = u.pos.dist(spot);
            let sent = matches!(&f.order, Order::Move(p) | Order::AttackMove(p) if p.dist(spot) <= 2 * T) && u.is_moving();
            if far > 3 * T && !sent {
                order_to(g, (self.level, self.home), &[id], spot, far < 7 * T);
            }
        }
    }

    /// The scouts and watchers in words, for working on them.
    pub(super) fn describe_eyes(&self, g: &Game) -> String {
        self.lookout
            .who
            .iter()
            .filter_map(|(id, e)| {
                let u = g.world.unit(*id)?;
                let what = match (e.look, e.post) {
                    _ if g.world.tick < e.away => "getting away".to_string(),
                    (Some(l), _) => format!("to see {:?}", self.squares(g).middle(l.square).tile()),
                    (_, Some(p)) if u.is_moving() => format!("off to watch {:?}", p.watch.tile()),
                    (_, Some(p)) => format!("watching {:?}", p.watch.tile()),
                    _ => "at their door".to_string(),
                };
                Some(format!("{} at {:?} {what}", g.world.kinds[u.kind].id, u.pos.tile()))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    /// Both sides' scouts and watchers for one second, as `decide5` has them.
    fn look_both(g: &mut Game, bots: &mut [crate::Bot; 2]) {
        each_looks(g, bots);
        let tick = g.world.tick;
        for b in bots.iter_mut() {
            let t = b.tactics.as_mut().unwrap();
            t.tidy_jobs(g);
            t.sort_parties(g, &b.intel, tick);
            t.run_scouts(g, &b.intel, tick);
        }
    }

    /// Twenty fighters of two kinds for each side by its home, the second's the twins of the
    /// first's.
    fn armies(g: &mut Game, home: Pos, enemy: Pos, twin: impl Fn(Pos) -> Pos) {
        let (slow, quick) = (kind(g, "marine"), kind(g, "vulture"));
        for i in 0..20 {
            let at = off(home, enemy, 8 + (i / 5) * 2, (i % 5) * 2 - 3);
            let at = Pos::new(at.x + 31, at.y + 17);
            let k = if i % 5 == 0 { quick } else { slow };
            g.spawn_unit(1, k, at);
            g.spawn_unit(2, k, twin(at));
        }
    }

    /// Who scouts and who stands watch, what each goes to look at, and where a watcher stands,
    /// are the twins of each other from the two ends of the map; there are two scouts for an
    /// army of twenty, of the quick kind; and the watchers together are worth no more than a
    /// twentieth of the army.
    #[test]
    fn who_looks_and_where_is_the_same_from_both_ends() {
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [0, 0]);
            let homes = [bots[0].intel.home, bots[1].intel.home];
            armies(&mut g, homes[0], homes[1], twin);
            // (More of them than anybody needs, so that a watcher or two is little.)
            for i in 0..40 {
                let at = off(homes[0], homes[1], 3 + i / 10, i % 10 - 5);
                let k = kind(&g, "marine");
                g.spawn_unit(1, k, at);
                g.spawn_unit(2, k, twin(at));
            }
            g.world.tick = 400 * SEC;
            for b in bots.iter_mut() {
                let t = b.tactics.as_mut().unwrap();
                (t.next_scout, t.lookout.next_watch) = (0, 0);
                t.objective = off(b.intel.home, b.intel.enemy_home, 12, 0);
            }
            for _ in 0..8 {
                g.world.tick += SEC;
                bots.iter_mut().for_each(|b| b.tactics.as_mut().unwrap().next_scout = 0);
                look_both(&mut g, &mut bots);
            }
            let out = |i: usize| -> Vec<_> {
                let t = bots[i].tactics.as_ref().unwrap();
                let read = |p: Pos| if i == 0 { p } else { twin(p) };
                let squares = t.squares(&g);
                let mut v: Vec<_> = t.lookout.who.iter().map(|(id, e)| (read(e.at), g.world.unit(*id).unwrap().kind, t.stands_watch(*id), e.look.map(|l| (read(squares.middle(l.square)), read(l.from))), e.post.map(|p| (read(p.watch), read(p.stand))))).collect();
                v.sort_by_key(|o| (o.0.x, o.0.y));
                v
            };
            let (ours, theirs) = (out(0), out(1));
            assert_eq!(ours, theirs, "{map}");
            let scouts: Vec<_> = ours.iter().filter(|o| !o.2).collect();
            assert_eq!(scouts.len(), 2, "{map}: {ours:?}");
            assert!(scouts.iter().all(|o| o.1 == kind(&g, "vulture") && o.3.is_some()), "{map}: {ours:?}");
            assert!(ours.iter().any(|o| o.2), "{map}: somebody stands watch: {ours:?}");
            let t = bots[0].tactics.as_ref().unwrap();
            let worth: u64 = ours.iter().filter(|o| o.2).map(|o| worth(&g, o.1) as u64).sum();
            assert!(worth * PART <= t.army_worth(&g), "{map}: {worth} of {}", t.army_worth(&g));
        }
    }

    /// An enemy worker is no danger to a scout: it walks on past it. An enemy fighter is, and it
    /// gets away from that one.
    #[test]
    fn a_scout_passes_a_worker() {
        for foe in ["scv", "marine"] {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let homes = [bots[0].intel.home, bots[1].intel.home];
            let from = off(homes[0], homes[1], 30, 0);
            let id = {
                let k = kind(&g, "scv");
                g.spawn_unit(1, k, from)
            };
            let other = kind(&g, foe);
            g.spawn_unit(2, other, off(homes[0], homes[1], 33, 1));
            each_looks(&mut g, &mut bots);
            let b = &mut bots[0];
            let t = b.tactics.as_mut().unwrap();
            assert!(b.intel.seen.iter().any(|s| s.kind == other), "it's in sight");
            let mut e = t.sets_out(&g, id, None, g.world.tick);
            assert_eq!(t.gets_away(&mut g, &b.intel, id, &mut e, SHY, 1), foe == "marine", "{foe}");
        }
    }

    /// A scout's way keeps clear of where another one died, for a while.
    #[test]
    fn a_scout_keeps_clear_of_where_another_died() {
        for map in EVEN {
            let (g, mut bots, _) = begun(map, [0, 0]);
            let b = &mut bots[0];
            b.intel.known.clear();
            let t = b.tactics.as_mut().unwrap();
            let k = kind(&g, "vulture");
            let to = off(b.intel.enemy_home, b.intel.home, 9, 0);
            let walked = |t: &Tactics| Way::for_a_scout(&g, &b.intel, k, to, &t.lookout.shunned()).tiles(&g, &b.intel, b.intel.home, usize::MAX);
            let clear = walked(t);
            let (x, y) = clear[clear.len() / 3];
            let grave = Pos::tile_center(x, y);
            let near = |way: &[(i32, i32)]| way.iter().map(|&(x, y)| Pos::tile_center(x, y).dist(grave)).min().unwrap();
            // (Two walls make a way of some maps: then there's no other, and it's walked.)
            let id = 77;
            t.lookout.who.insert(id, Eye { at: grave, hp: 1, worker: false, look: None, post: None, away: 0, stood: 0, given: 0, got_there: false });
            t.scouts.insert(id, (0, 0));
            t.count_the_lost(&g, 100 * SEC);
            assert_eq!((t.scouts_lost, t.lookout.graves.len()), (1, 1), "{map}");
            let after = walked(t);
            assert!(near(&after) > 6 * T, "{map}: {} tiles from it", near(&after) / T);
            t.count_the_lost(&g, (100 + MOURNED + 1) * SEC);
            assert!(t.lookout.graves.is_empty(), "{map}");
        }
    }

    /// A scout goes round a tower it knows of, out of its reach, and what it goes to look at is
    /// looked at from where the tower can't reach either, if it can be.
    #[test]
    fn a_scout_goes_round_a_tower() {
        for map in EVEN {
            let (mut g, mut bots, _) = begun(map, [0, 0]);
            let b = &mut bots[0];
            b.intel.known.clear();
            let k = kind(&g, "vulture");
            let start = off(b.intel.home, b.intel.enemy_home, 5, 0);
            let id = g.spawn_unit(1, k, start);
            let tower = (0..g.building_kinds.len()).find(|&b| g.building_combat[b].attacks.iter().any(|a| a.hits(false))).unwrap();
            let reach = g.building_combat[tower].attacks.iter().filter(|a| a.hits(false)).map(|a| a.range).max().unwrap();
            g.see_now();
            b.intel.update(&g);
            let t = b.tactics.as_mut().unwrap();
            t.put_on(&g, &b.intel, Job::Scout, &[id]);
            t.scouts.insert(id, (0, 0));
            t.mark_seen(&g, &b.intel, 0);
            let way = Way::for_a_scout(&g, &b.intel, k, b.intel.enemy_home, &[]).tiles(&g, &b.intel, start, usize::MAX);
            let (x, y) = way[way.len() / 3];
            b.intel.known.insert(9999, crate::intel::Known { kind: tower, x, y, ready_at: 0 });
            let at = middle_of_known(&g, &b.intel.known[&9999]);
            let (mut near, mut far) = (i64::MAX, 0);
            for _ in 0..40 {
                g.see_now();
                b.intel.update(&g);
                // (It's remembered: nobody's seen that it isn't there.)
                b.intel.known.insert(9999, crate::intel::Known { kind: tower, x, y, ready_at: 0 });
                let tick = g.world.tick;
                t.mark_seen(&g, &b.intel, tick);
                t.scout_on(&mut g, &b.intel, id, tick, &mut false);
                for _ in 0..TICKS_PER_SECOND {
                    t.find_a_way(&g, &b.intel);
                    g.step();
                }
                let pos = g.world.unit(id).unwrap().pos;
                near = near.min(pos.dist(at));
                far = far.max(pos.dist(start));
            }
            assert!(near > reach, "{map}: {} tiles from it, and it reaches {}", near / T, reach / T);
            assert!(far > start.dist(at), "{map}: it got past it: {} tiles", far / T);
        }
    }

    /// Something that detects is kept by the army once the enemy could have something that
    /// hides, a fighter as well as anything else: it goes along wherever the army goes, and it
    /// isn't the army's or the scouts' to send.
    #[test]
    fn what_detects_stays_with_the_army() {
        let (mut g, mut bots, _) = begun("causeways", [0, 0]);
        let homes = [bots[0].intel.home, bots[1].intel.home];
        let eye = (0..g.units.len()).find(|&k| g.combat_kinds[k].detects() && g.units[k].gather.is_empty() && !g.combat_kinds[k].flies && g.world.kinds[k].speed > 0).or_else(|| (0..g.units.len()).find(|&k| g.combat_kinds[k].detects() && g.units[k].gather.is_empty() && g.world.kinds[k].speed > 0)).unwrap();
        let marine = kind(&g, "marine");
        let army: Vec<u32> = (0..12).map(|i| g.spawn_unit(1, marine, off(homes[0], homes[1], 9 + i / 4, i % 4))).collect();
        let id = g.spawn_unit(1, eye, off(homes[0], homes[1], 3, 0));
        let to = off(homes[0], homes[1], 36, 0);
        g.order_move_units(&army, to);
        for s in 0..45u64 {
            each_looks(&mut g, &mut bots);
            let b = &mut bots[0];
            b.intel.hiders_possible = true;
            let t = b.tactics.as_mut().unwrap();
            (t.mode, t.objective) = (Mode::Attack, to);
            t.army = army.iter().copied().collect();
            t.tidy_jobs(&g);
            t.choose_what_detects(&g, &b.intel);
            assert_eq!(t.jobs.on(Job::Detect), vec![id], "{s} s");
            assert!(!t.fighters(&g).contains(&id));
            let at = t.anchor(&g, &army).unwrap();
            t.support(&mut g, &b.intel, at, at);
            let far = g.world.unit(id).unwrap().pos.dist(at) / T;
            assert!(s < 12 || far <= 8, "{s} s: {far} tiles from the army's middle");
            for _ in 0..TICKS_PER_SECOND {
                g.step();
            }
        }
        assert!(g.world.unit(id).unwrap().pos.dist(homes[0]) > 20 * T, "it went where they did");
    }

    /// An army that one watcher sees on its way here is told of, for a person's side as for a
    /// bot's, before it's near anything else; and one that stands at its own base isn't.
    #[test]
    fn what_a_watcher_sees_coming_is_told() {
        for advises in [true, false] {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let homes = [bots[0].intel.home, bots[1].intel.home];
            let marine = kind(&g, "marine");
            let post = off(homes[0], homes[1], 34, 0);
            let id = g.spawn_unit(1, marine, post);
            let wait: Vec<u32> = (0..10).map(|i| g.spawn_unit(2, marine, off(homes[1], homes[0], 4 + i / 5, i % 5))).collect();
            let look = |g: &mut Game, bots: &mut [crate::Bot; 2]| {
                g.world.tick += SEC;
                each_looks(g, bots);
                let b = &mut bots[0];
                let t = b.tactics.as_mut().unwrap();
                t.advises = advises;
                t.put_on(g, &b.intel, Job::Watch, &[id]);
                t.see_whats_coming(g, &b.intel, g.world.tick);
                t.coming()
            };
            assert_eq!(look(&mut g, &mut bots), None);
            for (i, &w) in wait.iter().enumerate() {
                let at = off(homes[0], homes[1], 38 + i as i64 / 5, i as i64 % 5 - 2);
                g.world.units.iter_mut().find(|u| u.id == w).unwrap().pos = at;
            }
            let told = look(&mut g, &mut bots);
            assert!(told.is_some_and(|(at, strength)| at.dist(post) < 9 * T && strength > 0), "{told:?}");
        }
    }

    /// Of two lots of the enemy's about as strong, far apart, it's the same one that's told of
    /// from one second to the next, whichever has a unit more just then; and the other once it's
    /// a good deal the stronger.
    #[test]
    fn whats_told_of_doesnt_leap_about() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let homes = [bots[0].intel.home, bots[1].intel.home];
        let marine = kind(&g, "marine");
        let at = [12, -12].map(|across| off(homes[0], homes[1], 36, across));
        assert!(at[0].dist(at[1]) > 20 * T);
        // (One that flies over each sees them.)
        let eye = kind(&g, "wraith");
        at.iter().for_each(|&p| _ = g.spawn_unit(1, eye, p));
        let mut lots = at.map(|p| (0..6).map(|i| g.spawn_unit(2, marine, off(p, homes[0], i / 3, i % 3))).collect::<Vec<u32>>());
        let far = off(homes[1], homes[0], 3, 0);
        let look = |g: &mut Game, bots: &mut [crate::Bot; 2]| {
            g.world.tick += SEC;
            each_looks(g, bots);
            let b = &mut bots[0];
            let t = b.tactics.as_mut().unwrap();
            t.see_whats_coming(g, &b.intel, g.world.tick);
            t.coming().expect("they're told of").0
        };
        let first = look(&mut g, &mut bots);
        let (on, other) = if first.dist(at[0]) < first.dist(at[1]) { (0, 1) } else { (1, 0) };
        // One of those told of is gone, so there are more of the others.
        let id = lots[on].pop().unwrap();
        g.world.units.iter_mut().find(|u| u.id == id).unwrap().pos = far;
        for s in 0..4 {
            assert!(look(&mut g, &mut bots).dist(at[on]) < 8 * T, "{s} s on it's still the same lot");
        }
        for _ in 0..3 {
            let id = lots[on].pop().unwrap();
            g.world.units.iter_mut().find(|u| u.id == id).unwrap().pos = far;
        }
        assert!(look(&mut g, &mut bots).dist(at[other]) < 8 * T, "there are three times as many of the others");
    }

    /// A watcher that's driven off its post waits where it's got to for as long as they're
    /// about, and goes back and stands there once they're gone.
    #[test]
    fn a_watcher_goes_back_to_its_post() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let homes = [bots[0].intel.home, bots[1].intel.home];
        let marine = kind(&g, "marine");
        let post = off(homes[0], homes[1], 30, 0);
        let id = g.spawn_unit(1, marine, post);
        let foe = g.spawn_unit(2, marine, off(homes[0], homes[1], 37, 0));
        let post = g.world.unit(id).unwrap().pos;
        let far = |g: &Game| g.world.unit(id).unwrap().pos.dist(post);
        each_looks(&mut g, &mut bots);
        let b = &mut bots[0];
        let t = b.tactics.as_mut().unwrap();
        t.put_on(&g, &b.intel, Job::Watch, &[id]);
        let e = t.sets_out(&g, id, Some(Post { watch: post, stand: post }), g.world.tick);
        t.lookout.who.insert(id, e);
        let mut driven = 0;
        for s in 0..45 {
            each_looks(&mut g, &mut bots);
            let b = &mut bots[0];
            let t = b.tactics.as_mut().unwrap();
            let tick = g.world.tick;
            t.keep_watch(&mut g, &b.intel, id, tick);
            assert!(t.stands_watch(id), "{s} s");
            for _ in 0..TICKS_PER_SECOND {
                t.find_a_way(&g, &b.intel);
                g.step();
            }
            driven = driven.max(far(&g));
            // (It comes nearer, and is gone.)
            let at = if s < 2 { off(homes[0], homes[1], 35, 0) } else { off(homes[1], homes[0], 3, 0) };
            g.world.units.iter_mut().find(|u| u.id == foe).unwrap().pos = at;
        }
        assert!(driven > 3 * T, "it's driven off: {driven}");
        assert!(far(&g) < 2 * T, "it's back: {} tiles off", far(&g) / T);
        assert!(matches!(g.fighter(id).unwrap().order, Order::Hold), "and stands there");
    }

    /// A watcher stays at a post that's still worth watching, however many others are wanted
    /// more by now, and it isn't sent on from one it's only just got to at all.
    #[test]
    fn a_watcher_isnt_sent_to_and_fro() {
        let mut tried = 0;
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [0, 0]);
            let homes = [bots[0].intel.home, bots[1].intel.home];
            armies(&mut g, homes[0], homes[1], twin);
            // (Bases of its own make more ways to watch.)
            let hall = g.buildings.iter().find(|b| b.owner == 1).unwrap().kind;
            let mut spots = g.base_spots();
            spots.sort_by_key(|&s| (spot_middle(s).dist(homes[0]), s));
            for &(x, y) in &spots[..3] {
                g.add_building(hall, 1, x, y, true);
            }
            g.world.tick = 400 * SEC;
            each_looks(&mut g, &mut bots);
            let b = &mut bots[0];
            let t = b.tactics.as_mut().unwrap();
            t.find_ways_in(&g, &b.intel, g.world.tick);
            let posts = t.posts(&g, &b.intel);
            let id = g.world.units.iter().find(|u| u.owner == 1 && u.kind == kind(&g, "marine")).unwrap().id;
            t.put_on(&g, &b.intel, Job::Watch, &[id]);
            let mut after = |t: &mut Tactics, watch: Pos, given: u64| {
                let e = Eye { given, ..t.sets_out(&g, id, Some(Post { watch, stand: watch }), g.world.tick) };
                t.lookout.who.insert(id, e);
                t.lookout.next_watch = 0;
                let tick = g.world.tick;
                t.post_watchers(&mut g, &b.intel, tick);
                t.lookout.who.get(&id).and_then(|e| e.post).map(|p| p.watch)
            };
            if posts.len() > WATCHERS {
                tried += 1;
                let last = posts.last().unwrap().0;
                assert_eq!(after(t, last, 0), Some(last), "{map}: it's still worth watching");
            }
            // (Nobody wants its own base watched.)
            assert_eq!(after(t, homes[0], 400 * SEC - 10 * SEC), Some(homes[0]), "{map}: it's only just there");
            assert_ne!(after(t, homes[0], 0), Some(homes[0]), "{map}");
        }
        assert!(tried > 0, "somewhere there's more to watch than there are watchers");
    }

    /// A fighter that detects is one of the army's again once it's all there is left of it.
    #[test]
    fn the_last_fighter_left_is_the_army() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let homes = [bots[0].intel.home, bots[1].intel.home];
        let eye = (0..g.units.len()).find(|&k| g.combat_kinds[k].detects() && g.units[k].gather.is_empty() && g.world.kinds[k].speed > 0).unwrap();
        let marine = kind(&g, "marine");
        let id = g.spawn_unit(1, eye, off(homes[0], homes[1], 5, 0));
        let other = g.spawn_unit(1, marine, off(homes[0], homes[1], 7, 0));
        each_looks(&mut g, &mut bots);
        let b = &mut bots[0];
        b.intel.hiders_possible = true;
        let t = b.tactics.as_mut().unwrap();
        // (Whatever it is in these teams, here it fights.)
        t.kinds[eye].fighter = true;
        let mut second = |army: &[u32]| {
            t.army = army.iter().copied().collect();
            t.choose_what_detects(&g, &b.intel);
            t.jobs.on(Job::Detect)
        };
        assert_eq!(second(&[id, other]), vec![id]);
        assert_eq!(second(&[other]), vec![id], "it goes with the other");
        assert_eq!(second(&[]), vec![], "the other's gone");
        assert_eq!(second(&[id]), vec![], "it's the army");
        assert_eq!(second(&[id, other]), vec![id], "and there's another again");
    }

    /// A side with no fighters sends a worker to look, but not while it's under attack, nor one
    /// of its last three.
    #[test]
    fn no_worker_scouts_while_the_base_falls() {
        let goes = |foes: i64, workers: usize| {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let homes = [bots[0].intel.home, bots[1].intel.home];
            (0..2 * SEC).for_each(|_| g.step());
            let ours: Vec<u32> = g.world.units.iter().filter(|u| u.owner == 1 && g.jobs.contains_key(&u.id)).map(|u| u.id).collect();
            assert!(ours.len() > FEW_WORKERS);
            let gone = &ours[workers.min(ours.len())..];
            g.world.units.retain(|u| !gone.contains(&u.id));
            let marine = kind(&g, "marine");
            (0..foes).for_each(|i| _ = g.spawn_unit(2, marine, off(homes[0], homes[1], 6, i)));
            for _ in 0..3 {
                g.world.tick = g.world.tick.max(60 * SEC) + SEC;
                bots[0].tactics.as_mut().unwrap().next_scout = 0;
                look_both(&mut g, &mut bots);
            }
            bots[0].tactics.as_ref().unwrap().scout_count()
        };
        assert_eq!(goes(0, 9), 1);
        assert_eq!(goes(5, 9), 0, "there are five marines in the base");
        assert_eq!(goes(0, FEW_WORKERS), 0, "there are only three left");
    }

    /// A fighter that was made a scout and turns out to be boxed in at home isn't one any
    /// longer, so another goes.
    #[test]
    fn one_thats_boxed_in_is_no_scout() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let homes = [bots[0].intel.home, bots[1].intel.home];
        let k = kind(&g, "vulture");
        let id = g.spawn_unit(1, k, off(homes[0], homes[1], 6, 0));
        each_looks(&mut g, &mut bots);
        let b = &mut bots[0];
        let t = b.tactics.as_mut().unwrap();
        t.make_scout(&mut g, &b.intel, id).unwrap();
        t.own_scouts.insert(id);
        t.scout_on(&mut g, &b.intel, id, 100 * SEC, &mut false);
        assert!(t.is_scout(id));
        t.stuck.insert(id);
        t.scout_on(&mut g, &b.intel, id, 101 * SEC, &mut false);
        assert!(!t.is_scout(id) && t.scout_count() == 0);
    }

    /// One that this side's sent out itself can still be sent by the player, and then it's theirs
    /// to spend: it isn't called home when it's hurt.
    #[test]
    fn the_player_can_take_over_a_scout() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let homes = [bots[0].intel.home, bots[1].intel.home];
        let k = kind(&g, "vulture");
        let id = g.spawn_unit(1, k, off(homes[0], homes[1], 20, 0));
        each_looks(&mut g, &mut bots);
        let b = &mut bots[0];
        let t = b.tactics.as_mut().unwrap();
        t.make_scout(&mut g, &b.intel, id).unwrap();
        t.own_scouts.insert(id);
        assert_eq!(t.make_scout(&mut g, &b.intel, id), Ok(()));
        assert_eq!(t.can_scout(&g, id), Err("ALREADY SCOUTING"), "it's the player's already");
        g.fighters.get_mut(&id).unwrap().hp /= 3;
        t.scout_on(&mut g, &b.intel, id, 100 * SEC, &mut false);
        assert!(t.is_scout(id));
    }

    /// A main building of the enemy's that's seen going up counts at once as one it has, for
    /// whoever wants as many (`parity` in the build layer), and it's told of as a good target.
    #[test]
    fn a_hall_going_up_is_known_at_once() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let homes = [bots[0].intel.home, bots[1].intel.home];
        g.world.tick = 120 * SEC;
        let hall = g.buildings.iter().find(|b| b.owner == 2).unwrap().kind;
        let at = off(homes[1], homes[0], 24, 0);
        // (One that flies sees up to high ground.)
        let eye = kind(&g, "wraith");
        g.spawn_unit(1, eye, off(homes[1], homes[0], 27, 0));
        let halls = |b: &crate::Bot, g: &Game| b.intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty()).count();
        each_looks(&mut g, &mut bots);
        let before = halls(&bots[0], &g);
        let (x, y) = at.tile();
        g.add_building(hall, 2, x, y, false);
        each_looks(&mut g, &mut bots);
        assert!(g.visible(1, x + 1, y + 1), "it's in sight");
        assert_eq!(halls(&bots[0], &g), before + 1);
        let t = bots[0].tactics.as_ref().unwrap();
        assert!(t.young_halls(&g, &bots[0].intel).iter().any(|p| p.dist(at) < 5 * T));
    }
}
