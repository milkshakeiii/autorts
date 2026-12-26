//! Raids: a few units sent at the enemy's workers while its army's elsewhere.
//!
//! - **One at a time**, from home or while the army attacks. Not while the army falls back, nor
//!   with more at home than a few units can see to.
//! - **Who**: healthy fighters near each other, of one kind of moving and about as fast, that little
//!   of what's known of the enemy's army could both hit and keep up with (`raider`). Two to
//!   five, an eighth of all there are at most, or just a pair while the army's small. From home
//!   they're as few as kill a worker a second between them.
//! - **Where**: a base away from the enemy's army and from its first, a new one before an old
//!   one, by how far it is with the dangers on the way counted (`raid_target`). Never the one
//!   the army's headed for, and never a far one.
//! - **The way** keeps clear of the enemy (`route`). On it only what's as fast as they are is a
//!   danger. They don't stop for what they can pass.
//! - **At the workers** they shoot workers, follow them when they run and come back to where the
//!   rest work, and see off a weak defender first if that's quick. They're off before those
//!   who'd beat them are on them: to the next base while more than half of them are left, and
//!   then home, or to the army.
//! - Nobody stands about: a raid that gets no nearer for ten seconds, or finds nothing to do for
//!   four, tries another base or goes home, and one that's badly hurt goes home alone.
//! - It's led once a second, and four times a second with anybody near who could hit it.
//!
//! What size and how far was settled by what 700 raids killed and lost (2026-12-22): small ones
//! to near bases pay with any team, and pay most with the army out attacking. Over 224 matches
//! of a side with them against one without there were three raids a match and four in five got
//! there; they killed 14 workers a match, and 280 of worth for every 100 lost. That won no more
//! matches (50.9% to 49.1%, give or take 1.8) and lost none: the side they were sent at gathered
//! only 3% less a minute.
//!
//! No fight's tried out for any of it. Strengths are added up: a raid's over before a trial of
//! it would be answered.

use super::jobs::Need;
use super::route::{Going, Way};
use super::*;

/// No raid sets out before this, in seconds, and none within so many of the last one's end.
const FIRST: u64 = 150;
const REST: u64 = 15;
/// Whether one could go is looked at this often, in seconds.
const LOOK_EVERY: u64 = 2;
/// How many go, at least and at most.
const A_PAIR: usize = 2;
const A_FEW: usize = 5;
/// They set out from one place: from within this of one of them, in tiles. (Of 29 raids read
/// through, eleven were made up of units twenty to seventy tiles from each other: whoever was in
/// front went back across the map to meet the rest, or one came along behind by itself,
/// 2026-12-23.)
const ABREAST: i64 = 14;
/// What those who go from home do at least in damage a second, all told, in thousandths: about a
/// worker's health. (Of 164 raids from home, those that did under 35 a second killed 57 of worth
/// for every 100 lost and those that did over 60 145, 2026-12-22. With the army out any will do.)
const FIREPOWER: i64 = 45_000;
/// A raider is at least this healthy when it sets out, and goes home by itself below that, in
/// percent.
const HEALTHY: i64 = 70;
const HURT: i64 = 35;
/// At most this much of the enemy's known army may both hit a raider and keep up with it, in
/// percent.
const CAUGHT: i64 = 10;
/// Raiders' speeds are within this of each other, in percent.
const APART: i64 = 15;
/// What's within its reach of a raider and this many tiles more is upon it: at the workers, and
/// on the way.
const UPON: i64 = 7;
const UPON_ON_THE_WAY: i64 = 4;
/// And with one this near its reach, in tiles, a raid's led four times a second.
const SOON: i64 = 8;
/// It leaves when those upon it come to more than this much of its strength, in percent. (They'd
/// shoot at it while it shoots at workers.)
const LEAVES_AT: i64 = 60;
/// So many seconds after it's driven off it isn't driven off again: it's getting away.
const AWAY: u64 = 5;
/// A defender that's weaker than that is shot first if it falls within so many seconds.
const QUICK: i64 = 6;
/// So many seconds with no worker about is a base with none, and so many with nobody shooting
/// or on the move one where they can't get at any.
const NONE_LEFT: u64 = 4;
/// Bases it goes on to at most, the first counted.
const BASES: u8 = 3;
/// It gets nearer within this many seconds, or tries something else.
const NO_NEARER: u64 = 10;
/// The farthest it goes, in tiles, dangers and all: from home, with the enemy's army free to
/// answer, and with this side's out attacking. (Of 285 raids, those from home to nearer than 80
/// killed 150 of worth for every 100 lost and those to farther 70; with the army out it was 350
/// under 80, 220 up to 100 and 120 beyond, 2026-12-22.)
const TOO_FAR: i64 = 80;
const TOO_FAR_THEN: i64 = 100;
/// No raid's more than one part in so many of all there is. (Those that were more lost twice
/// what they killed from home, and killed no more than they lost with the army out; the smaller
/// ones killed 150 and 350 for every 100, 2026-12-22.)
const PART: i64 = 8;

/// Whose job it is to get home by themselves, hurt.
pub(super) const HURT_ONES: Job = Job::Raid(0);

/// The raid that's out. Who's on it is in the table (`Job::Raid(no)`).
#[derive(Clone, Debug)]
struct Out {
    no: u32,
    /// How many set out.
    sent: usize,
    /// The main building of the base it's after, and where its workers are, or the one of them
    /// it's following; on the way back, where to.
    hall: Pos,
    target: Pos,
    arrived: Option<u64>,
    workers_seen: u64,
    /// When one of them last had something to do there.
    busy: u64,
    /// How many bases it's gone for.
    bases: u8,
    home: bool,
    /// Seeing off who's upon it first.
    fights: bool,
    /// The nearest it's been to where it's going (as `Way::cost` has it), and when; and how
    /// often the way there has turned out much longer.
    nearest: (u32, u64),
    detours: u8,
    /// When it was last driven off.
    off: Option<u64>,
}

/// What the raids keep to themselves.
#[derive(Clone, Debug, Default)]
pub(super) struct Raids {
    out: Option<Out>,
    made: u32,
    /// When to look again whether one could go, and how many looks have found nowhere to go to
    /// (the next kind of raider has its turn then).
    next: u64,
    looks: usize,
    /// Bases to leave alone, and until when.
    alone: Vec<(Pos, u64)>,
}

impl Raids {
    /// In words, for `trace`.
    pub(super) fn says(&self, read: impl Fn(Pos) -> Pos) -> String {
        let out = self.out.as_ref().map(|r| (r.no, read(r.hall), read(r.target), (r.arrived, r.workers_seen), r.bases, (r.home, r.fights), r.nearest, r.detours));
        format!("raid {out:?}, next {}, left alone {:?}", self.next, self.alone.iter().map(|a| (read(a.0), a.1)).collect::<Vec<_>>())
    }
}

/// Whose walk a raid's is.
fn walk(no: u32) -> (Job, u32) {
    (Job::Raid(no), 0)
}

impl Tactics {
    /// The raids, once a second: after the scouts are chosen, and before the guards.
    pub(super) fn run_raids(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        let sec = TICKS_PER_SECOND as u64;
        self.raids.alone.retain(|a| tick < a.1);
        self.see_hurt_home(g, intel);
        if self.raids.out.is_some() {
            self.lead_on(g, intel, tick);
        } else if tick >= self.raids.next.max(FIRST * sec) {
            self.raids.next = tick + LOOK_EVERY * sec;
            self.raids.out = self.send_raid(g, intel, tick);
        }
    }

    /// Who's on a raid, alive. (The dead leave the table once a second.)
    fn raiders(&self, g: &Game, no: u32) -> Vec<u32> {
        self.jobs.on(Job::Raid(no)).into_iter().filter(|&id| g.world.unit(id).is_some()).collect()
    }

    /// The raid's next step.
    fn lead_on(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        let Some(r) = self.raids.out.take() else { return };
        self.raids.out = self.lead_raid(g, intel, tick, r);
        if self.raids.out.is_none() {
            self.raids.next = tick + REST * TICKS_PER_SECOND as u64;
        }
    }

    /// With somebody in sight who could be on it soon a raid's led at the pace of the small
    /// decisions. (Once a second it ran three seconds more into whoever it met: 84 of the 200
    /// raiders lost in 70 matches died on the way out and 73 in the eight seconds after they'd
    /// been driven off, and seven among the workers, 2026-12-22.)
    pub(super) fn raid_looks_out(&mut self, g: &mut Game, intel: &Intel) {
        let Some(r) = &self.raids.out else { return };
        let on_it: Vec<(Pos, bool)> = self.raiders(g, r.no).into_iter().filter_map(|id| g.world.unit(id)).map(|u| (u.pos, g.combat_kinds[u.kind].flies)).collect();
        let soon = |s: &Seen| intel.power[s.kind] > 0 && !self.kinds[s.kind].worker && on_it.iter().any(|&(p, flies)| s.pos.dist(p) < self.kinds[s.kind].range + SOON * T && self.can_hit(g, s.kind, flies));
        if intel.seen.iter().any(soon) {
            self.lead_on(g, intel, g.world.tick);
        }
    }

    /// Those who were too badly hurt to go on, each on its own careful way home. They're the
    /// army's again when they're there.
    fn see_hurt_home(&mut self, g: &mut Game, intel: &Intel) {
        for id in self.jobs.on(HURT_ONES) {
            let Some(at) = g.world.unit(id).map(|u| u.pos) else { continue };
            let there = g.buildings.iter().any(|b| b.owner == self.me && g.building_center(b).dist(at) < 12 * T);
            if there || matches!(self.walk_to(g, intel, (HURT_ONES, id), &[id], intel.home, None), Going::There | Going::NoWay) {
                self.end_walk((HURT_ONES, id));
                self.take_off(&[id]);
                // (Home, it's at the front door with whoever's new, and goes out with them: it
                // used to be sent after the army by itself in the same second.)
                self.field.post.out.remove(&id);
            }
        }
    }

    /// A raid's new way is worked out, or that of one who's going home hurt: it's taken at once.
    pub(super) fn raid_walks_on(&mut self, g: &mut Game, intel: &Intel, who: (Job, u32)) {
        if who.0 == HURT_ONES {
            self.walk_to(g, intel, who, &[who.1], intel.home, None);
            return;
        }
        let Some(r) = self.raids.out.clone().filter(|r| r.arrived.is_none()) else { return };
        let ids = self.raiders(g, r.no);
        self.walk_to(g, intel, walk(r.no), &ids, r.target, Some(r.target).filter(|_| !r.home));
    }

    /// The raid a unit is on, for the small decisions: whether it's on its way back, and
    /// where the workers are that it's after.
    pub(super) fn raid_of(&self, id: u32) -> Option<(bool, Pos)> {
        let Some(Job::Raid(no)) = self.jobs.of(id) else { return None };
        if Job::Raid(no) == HURT_ONES {
            return Some((true, self.home));
        }
        self.raids.out.as_ref().filter(|r| r.no == no).map(|r| (r.home, r.target))
    }

    /// Whether a unit's on a raid that's seeing off who's upon it, and not after the workers
    /// just now.
    pub(super) fn raid_fights(&self, id: u32) -> bool {
        matches!((self.jobs.of(id), &self.raids.out), (Some(Job::Raid(no)), Some(r)) if r.no == no && r.fights)
    }

    /// Whether a base is the one the army's headed for (`headed_for`), or a party of it is when
    /// it's split up to finish the enemy off: never a raid's.
    fn the_armys(&self, hall: Pos) -> bool {
        self.headed_for().into_iter().chain(self.field.finish.parts.iter().map(|p| p.to)).any(|a| a.dist(hall) < 12 * T)
    }

    // ---- Sending one ----

    /// Sends a raid, if there's anyone to go and anywhere to go to.
    fn send_raid(&mut self, g: &mut Game, intel: &Intel, tick: u64) -> Option<Out> {
        let everyone = self.everyone(g);
        if matches!(self.mode, Mode::Retreat(_)) || self.army_threat().is_some_and(|t| t.1 * 4 > power(g, intel, &everyone)) {
            return None;
        }
        // What kinds there are to send, the best first, each with who'd go along with it.
        // (Not who's boxed in, mending or stepping back: `who_could` wouldn't give them.)
        let free = |id: u32| self.jobs.of(id).is_none() && !self.stuck.contains(&id) && !self.mending.contains(&id) && !self.pulled.contains_key(&id);
        let able: Vec<(u32, usize)> = everyone.iter().filter_map(|&id| Some((g.world.unit(id)?, g.fighter(id)?))).filter(|(u, f)| free(u.id) && self.could_raid(g, intel, u, f)).map(|(u, _)| (u.id, u.kind)).collect();
        let kinds: BTreeSet<usize> = able.iter().map(|a| a.1).collect();
        let mut leads: Vec<(i64, usize)> = kinds.iter().filter_map(|&k| self.raider(g, intel, k).map(|v| (v, k))).collect();
        leads.sort_by_key(|&(v, k)| (std::cmp::Reverse(v), k));
        leads.retain(|&(_, lead)| able.iter().filter(|a| kinds.contains(&a.1) && self.goes_with(g, intel, lead, a.1)).count() >= A_PAIR);
        let lead = leads.get(self.raids.looks % leads.len().max(1))?.1;
        // (One kind a look: if this one finds nobody or nowhere, the next has its turn.)
        self.raids.looks += 1;
        let from: Vec<u32> = able.iter().filter(|a| self.goes_with(g, intel, lead, a.1)).map(|a| a.0).collect();
        let (at, from) = self.together(g, intel, &from)?;
        let slowest = from.iter().filter_map(|&id| g.world.unit(id)).map(|u| g.world.kinds[u.kind].speed as i64).min()?;
        let from_home = self.mode != Mode::Attack;
        // (As many as are likely to go, for what they'd dare: a pair that dared what five would
        // turned back as soon as it had set out.)
        let most = power(g, intel, &everyone) / PART;
        let one = (from.iter().map(|&id| intel.unit_power(g, id)).sum::<i64>() / from.len() as i64).max(1);
        let blow = (from.iter().filter_map(|&id| g.world.unit(id)).map(|u| self.kinds[u.kind].dps).sum::<i64>() / from.len() as i64).max(1);
        let likely = if from_home { (FIREPOWER + blow - 1) / blow } else { A_FEW as i64 }.min(most / one).min(from.len() as i64).clamp(A_PAIR as i64, A_FEW as i64);
        let (hall, target) = self.raid_target(g, intel, tick, at, lead, slowest, one * likely)?;
        let no = self.raids.made + 1;
        let job = Job::Raid(no);
        let need = Need { to: target, within: 120, strength: i64::MAX, count: A_FEW };
        let mut ids = self.who_could(g, intel, job, &need, |u, _| from.contains(&u.id));
        while ids.len() > A_PAIR && power(g, intel, &ids) > most {
            ids.pop();
        }
        if from_home {
            let blows = |n: usize| ids[..n].iter().filter_map(|&id| g.world.unit(id)).map(|u| self.kinds[u.kind].dps).sum::<i64>();
            let enough = (A_PAIR..=ids.len()).find(|&n| blows(n) >= FIREPOWER)?;
            ids.truncate(enough);
        }
        if ids.len() < A_PAIR {
            return None;
        }
        self.raids.made = no;
        self.raids.looks = 0;
        self.put_on(g, intel, job, &ids);
        self.walk_to(g, intel, walk(no), &ids, target, Some(target));
        Some(Out { no, sent: ids.len(), hall, target, arrived: None, workers_seen: tick, busy: tick, bases: 1, home: false, fights: false, nearest: (u32::MAX, tick), detours: 0, off: None })
    }

    /// Those of some units who are near each other, and the one they're about: where there are
    /// most of them, up to a few, and of several such places the one farthest on. `None` if
    /// each is by itself.
    fn together(&self, g: &Game, intel: &Intel, ids: &[u32]) -> Option<(Pos, Vec<u32>)> {
        let all: Vec<(u32, Pos)> = ids.iter().filter_map(|&id| g.world.unit(id)).map(|u| (u.id, u.pos)).collect();
        let about = |p: Pos| all.iter().filter(move |o| o.1.dist(p) < ABREAST * T);
        let at = all.iter().map(|o| o.1).max_by_key(|&p| (about(p).count().min(A_FEW), -p.dist(intel.enemy_home), intel.frame.key(p)))?;
        Some((at, about(at).map(|o| o.0).collect())).filter(|(_, ids): &(Pos, Vec<u32>)| ids.len() >= A_PAIR)
    }

    /// Whether a unit could go on a raid as it is now, whatever's known of the enemy.
    fn could_raid(&self, g: &Game, intel: &Intel, u: &autorts_sim::world::Unit, f: &Fighter) -> bool {
        let k = &self.kinds[u.kind];
        let ck = &g.combat_kinds[u.kind];
        k.mobile
            && k.deploys_to.is_none()
            && f.casting.is_none()
            && f.hp * 100 >= g.max_hp(u.kind) * HEALTHY
            && ck.attacks.iter().any(|a| a.hits(false))
            // (The army leans on these: who mends, who's a help to all around, and, against an
            // enemy that hides, who sees them.)
            && ck.heals().is_none()
            && !ck.abilities.iter().any(|a| matches!(a.rules, AbilityRules::Buff { on: BuffOn::Aura, .. }))
            && !(k.detects && (intel.seen_invisible || intel.hiders_possible))
            // (Nobody's taken out of a fight.)
            && !intel.seen.iter().any(|s| intel.power[s.kind] > 0 && !self.kinds[s.kind].worker && s.pos.dist(u.pos) < 12 * T)
    }

    /// How good a raider a kind makes against what's known of the enemy's army: `None` if too
    /// much of that could both hit it and keep up with it. The fast before the slow, then those
    /// with some reach; and before either those who come where they're not looked for: over the
    /// cliffs, through the air, or unseen.
    fn raider(&self, g: &Game, intel: &Intel, kind: usize) -> Option<i64> {
        let speed = |k: usize| g.world.kinds[k].speed as i64;
        let flies = g.combat_kinds[kind].flies;
        let share = self.share_of_theirs(intel, |e| self.can_hit(g, e, flies) && speed(e) * 105 > speed(kind) * 100);
        let unseen = Self::veils(g, kind);
        if share > if unseen { 3 * CAUGHT } else { CAUGHT } {
            return None;
        }
        let over = g.world.layers[g.world.kinds[kind].layer].mask != autorts_sim::terrain::WALK;
        Some(speed(kind) * (100 + 5 * (self.kinds[kind].range / T).min(6)) / 100 * if unseen { 150 } else { 100 } / 100 * if over { 125 } else { 100 } / 100)
    }

    /// How much of the enemy's army, as far as it's known, is of kinds like this: in percent.
    fn share_of_theirs(&self, intel: &Intel, like: impl Fn(usize) -> bool) -> i64 {
        let (mut some, mut all) = (0, 0);
        for m in intel.roster() {
            all += intel.power[m.kind];
            some += if like(m.kind) { intel.power[m.kind] } else { 0 };
        }
        some * 100 / all.max(1)
    }

    /// Whether one kind can go along with another: over the same ground, and about as fast.
    fn goes_with(&self, g: &Game, intel: &Intel, lead: usize, kind: usize) -> bool {
        let (a, b) = (&g.world.kinds[lead], &g.world.kinds[kind]);
        let mask = |k: &autorts_sim::world::UnitKind| g.world.layers[k.layer].mask;
        mask(a) == mask(b) && (a.speed as i64 - b.speed as i64).abs() * 100 <= a.speed as i64 * APART && self.raider(g, intel, kind).is_some()
    }

    // ---- Where to ----

    /// The best base to raid from a place, for raiders of a kind and this strong together: its
    /// main building, and where its workers are.
    fn raid_target(&self, g: &Game, intel: &Intel, tick: u64, from: Pos, kind: usize, slowest: i64, strength: i64) -> Option<(Pos, Pos)> {
        let sec = TICKS_PER_SECOND as u64;
        let flies = g.combat_kinds[kind].flies;
        // Its main buildings, and when each was finished or is due to be.
        let mut halls: Vec<(Pos, u64)> = intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty()).map(|k| (middle(g, k), k.ready_at)).collect();
        // (Its first is where it is, seen or not.)
        if intel.scouted_at.is_none() && !halls.iter().any(|h| h.0.dist(intel.enemy_home) < 6 * T) {
            halls.push((intel.enemy_home, 0));
        }
        let theirs: Vec<Pos> = intel.roster().filter(|m| m.placed && m.tick + 40 * sec >= tick && intel.power[m.kind] > 0).map(|m| m.pos).collect();
        // Its first is where whoever it makes comes from: not that one, unless little of its army
        // can hit them.
        let shy = self.share_of_theirs(intel, |e| self.can_hit(g, e, flies)) >= 34;
        let mut halls: Vec<(Pos, u64, Pos)> = halls.into_iter().map(|(h, ready)| (h, ready, self.worker_line(g, intel, h))).collect();
        halls.retain(|(h, _, line)| {
            !self.raids.alone.iter().any(|a| a.0.dist(*h) < 6 * T)
                && !self.the_armys(*h)
                && !(shy && h.dist(intel.enemy_home) < 6 * T)
                && self.defenders(g, intel, tick, *line, flies) * 2 <= strength
        });
        if halls.is_empty() {
            return None;
        }
        // How far each is from here, in tiles, dangers and all: one field does for all of them.
        let way = Way::careful(g, intel, kind, slowest, from, Some(from));
        halls
            .into_iter()
            .filter_map(|(h, ready, line)| way.cost(g, intel, line).map(|c| (h, ready, line, c as i64 / 10)))
            .filter(|b| b.3 <= self.too_far())
            .max_by_key(|&(h, ready, _, far)| {
                let clear = theirs.iter().map(|a| a.dist(h)).min().unwrap_or(40 * T).min(40 * T);
                let new = ready + 90 * sec > tick && h.dist(intel.enemy_home) >= 6 * T;
                (2 * clear + h.dist(intel.enemy_home).min(40 * T) - far * T * 8 / 10 + if new { 20 * T } else { 0 }, intel.frame.key(h))
            })
            .map(|(h, _, line, _)| (h, line))
    }

    fn too_far(&self) -> i64 {
        if self.mode == Mode::Attack { TOO_FAR_THEN } else { TOO_FAR }
    }

    /// What of the enemy's at a base could hit a raid there, in strength: fighters seen about it
    /// in the last forty seconds, and what shoots.
    fn defenders(&self, g: &Game, intel: &Intel, tick: u64, at: Pos, flies: bool) -> i64 {
        let units: i64 = intel.roster().filter(|m| m.placed && m.tick + 40 * TICKS_PER_SECOND as u64 >= tick && m.pos.dist(at) < 14 * T && self.can_hit(g, m.kind, flies)).map(|m| intel.power[m.kind]).sum();
        let towers: i64 = intel.known.values().filter(|k| shoots(g, k.kind, flies).is_some() && middle(g, k).dist(at) < 9 * T).map(|k| intel.building_power[k.kind]).sum();
        units + towers
    }

    /// Where a base's workers are: between its main building and what they gather.
    fn worker_line(&self, g: &Game, intel: &Intel, hall: Pos) -> Pos {
        let nodes = g.nodes.iter().filter(|n| n.remaining_milli > 0).map(|n| Pos::new(n.rect.0 * TILE + n.rect.2 * TILE / 2, n.rect.1 * TILE + n.rect.3 * TILE / 2)).filter(|p| p.dist(hall) < 9 * T);
        intel.frame.mean(nodes).and_then(|patches| intel.frame.mean([hall, patches].into_iter())).unwrap_or(hall)
    }

    // ---- Out on one ----

    /// A second of the raid that's out: `None` when it's over, and whoever's left is the army's
    /// again.
    fn lead_raid(&mut self, g: &mut Game, intel: &Intel, tick: u64, mut r: Out) -> Option<Out> {
        let sec = TICKS_PER_SECOND as u64;
        let by = self.home;
        // One that's badly hurt goes home by itself.
        let hurt: Vec<u32> = self.raiders(g, r.no).into_iter().filter(|&id| !r.home && g.world.unit(id).zip(g.fighter(id)).is_some_and(|(u, f)| f.hp * 100 < g.max_hp(u.kind) * HURT)).collect();
        if !hurt.is_empty() {
            self.put_on(g, intel, HURT_ONES, &hurt);
            self.see_hurt_home(g, intel);
        }
        let ids = self.raiders(g, r.no);
        let Some(at) = self.anchor(g, &ids) else {
            self.raids.alone.push((r.hall, tick + 60 * sec));
            self.end_walk(walk(r.no));
            return None;
        };
        let units: Vec<&autorts_sim::world::Unit> = ids.iter().filter_map(|&id| g.world.unit(id)).collect();
        let slowest = units.iter().map(|u| g.world.kinds[u.kind].speed as i64).min().unwrap_or(1);
        let kind = units.iter().map(|u| u.kind).max_by_key(|&k| (g.world.kinds[k].radius, k)).unwrap();
        let flies = g.combat_kinds[kind].flies;
        let strength = power(g, intel, &ids);
        let (hp, max) = units.iter().filter_map(|u| Some((g.fighter(u.id)?.hp, g.max_hp(u.kind)))).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let fit = ids.len() * 2 > r.sent && hp * 2 > max;

        if r.home {
            return self.bring_raid_home(g, intel, tick, r, &ids, at);
        }

        // Who's upon them. On the way that's those who could keep up; the rest are gone past,
        // unless they're near enough to shoot as it is.
        let there = r.arrived.is_some();
        let ahead = |k: usize| match (there, g.world.kinds[k].speed as i64 * 105 > slowest * 100) {
            (true, _) => UPON * T,
            (false, true) => UPON_ON_THE_WAY * T,
            (false, false) => T,
        };
        let shown: Vec<Pos> = units.iter().filter(|u| !g.invisible(u.id) || self.found_out(g, intel, u.pos)).map(|u| u.pos).collect();
        let foes: Vec<&Seen> = intel
            .seen
            .iter()
            .filter(|s| intel.power[s.kind] > 0 && !self.kinds[s.kind].worker && self.can_hit(g, s.kind, flies))
            .filter(|s| shown.iter().any(|p| p.dist(s.pos) < self.kinds[s.kind].range + ahead(s.kind)))
            .collect();
        let towers: i64 = intel.known.values().filter(|k| shoots(g, k.kind, flies).is_some_and(|reach| shown.iter().any(|p| p.dist(middle(g, k)) < reach + g.building_kinds[k.kind].w.max(g.building_kinds[k.kind].h) as i64 * T / 2 + 2 * T))).map(|k| intel.building_power[k.kind]).sum();
        let upon = foes.iter().map(|s| s.power).sum::<i64>() + towers;
        // (Not again by the same ones while they're still getting away from them.)
        let driven_off = upon * 100 > strength * LEAVES_AT && r.off.is_none_or(|t| tick >= t + AWAY * sec);
        // At the workers a weak one's shot first, if it falls soon. (On the way nobody's fought:
        // one more's never far.)
        let blows: i64 = units.iter().map(|u| self.kinds[u.kind].dps).sum();
        let hits_all = foes.iter().all(|s| units.iter().any(|u| self.can_hit(g, u.kind, s.flies)));
        r.fights = there && !driven_off && towers == 0 && !foes.is_empty() && hits_all && foes.iter().map(|s| s.hp).sum::<i64>() <= blows * QUICK;

        let mut leave = (driven_off && there).then_some(30);
        if !there {
            let left = self.way_left(g, intel, walk(r.no), at);
            // (The army's on its way to that one now; or more of the enemy's has been seen there
            // since than they'd stay for.)
            if self.the_armys(r.hall) {
                leave = Some(5);
            } else if self.defenders(g, intel, tick, r.target, flies) * 100 > strength * LEAVES_AT {
                leave = Some(30);
            } else if driven_off {
                // Somebody's in the way. Is this still the base to go for, from here and round
                // them?
                r.off = Some(tick);
                for &id in &ids {
                    self.hide(g, id);
                }
                if self.raid_target(g, intel, tick, at, kind, slowest, strength).is_none_or(|n| n.0.dist(r.hall) > 2 * T) {
                    leave = Some(30);
                }
            }
            if leave.is_none() {
                match self.walk_to(g, intel, walk(r.no), &ids, r.target, Some(r.target)) {
                    Going::There => r.arrived = Some(tick),
                    Going::NoWay => leave = Some(120),
                    Going::OnTheWay | Going::Waiting => {}
                }
                if at.dist(r.target) < 9 * T && left.is_some_and(|l| l < 150) {
                    r.arrived = Some(tick);
                }
                if r.arrived.is_some() {
                    self.end_walk(walk(r.no));
                    (r.workers_seen, r.busy) = (tick, tick);
                    self.close_in(g, &ids, r.target);
                } else if !gets_nearer(&mut r, left, tick) || left.is_some_and(|l| l as i64 > self.too_far() * 10 * 5 / 4) {
                    leave = Some(60);
                }
            }
        } else if leave.is_none() {
            let near = self.workers_to_shoot(g, intel, &ids, at, r.hall);
            // (Those with nothing in reach shoot at whatever building's near. That's nothing to
            // stay for: a pair did it for a minute, nine tiles from the workers.)
            let at_it = |f: &Fighter| matches!(f.target, Some(Target::Unit(_))) || f.casting.is_some() || matches!(f.order, Order::Attack(_));
            let idle: Vec<u32> = ids.iter().copied().filter(|&id| g.fighter(id).is_some_and(|f| !at_it(f))).collect();
            let doing = ids.len() > idle.len() || units.iter().any(|u| u.is_moving());
            if let Some(p) = near {
                r.workers_seen = tick;
                r.target = p;
                if p.dist(at) > 6 * T {
                    order_to(g, by, &idle, p, false);
                }
            } else if self.shoot_a_site(g, intel, &ids, r.hall, blows) {
                r.workers_seen = tick;
            } else {
                // Whoever they followed is dead or out of sight. A foe they'd see off is seen
                // off by all of them, and then it's back to where the rest work: the base is
                // done with once nobody's there either.
                let line = self.worker_line(g, intel, r.hall);
                let back = line.dist(at) > 5 * T;
                if let Some(foe) = foes.iter().filter(|_| r.fights).min_by_key(|s| (s.pos.dist(at), intel.frame.key(s.pos))) {
                    order_to(g, by, &idle, foe.pos, true);
                } else if back {
                    r.target = line;
                    order_to(g, by, &idle, line, false);
                }
                if tick > r.workers_seen + if back { NO_NEARER } else { NONE_LEFT } * sec {
                    leave = Some(60);
                }
            }
            if doing {
                r.busy = tick;
            } else if tick > r.busy + NONE_LEFT * sec {
                leave = Some(60);
            }
        }
        if let Some(alone) = leave {
            // Somewhere else, if there's a base to go for from here and enough of them left and in
            // good enough health, and otherwise home. (The way's worked out this same tick.)
            self.raids.alone.push((r.hall, tick + alone * sec));
            self.end_walk(walk(r.no));
            r.fights = false;
            let next = if r.bases < BASES && fit { self.raid_target(g, intel, tick, at, kind, slowest, strength) } else { None };
            r.arrived = None;
            r.nearest = (u32::MAX, tick);
            r.detours = 0;
            match next {
                Some((hall, target)) => {
                    (r.hall, r.target) = (hall, target);
                    r.bases += 1;
                    self.walk_to(g, intel, walk(r.no), &ids, target, Some(target));
                }
                None => {
                    r.home = true;
                    r.target = self.raids_way_back(g, intel, at);
                    self.walk_to(g, intel, walk(r.no), &ids, r.target, None);
                }
            }
            if driven_off && there {
                r.off = Some(tick);
                for &id in &ids {
                    self.hide(g, id);
                }
            }
        }
        Some(r)
    }

    /// The last of the way in: unseen, for those that can be.
    fn close_in(&self, g: &mut Game, ids: &[u32], target: Pos) {
        for &id in ids {
            self.hide(g, id);
        }
        order_to(g, self.home, ids, target, false);
    }

    /// Whether something of the enemy's that's known could see an invisible unit at a place.
    fn found_out(&self, g: &Game, intel: &Intel, at: Pos) -> bool {
        intel.seen.iter().any(|s| self.kinds[s.kind].detects && s.pos.dist(at) < 11 * T) || intel.known.values().any(|k| g.building_combat[k.kind].detects && middle(g, k).dist(at) <= g.building_combat[k.kind].sight)
    }

    /// The worker to go for at a base, from where the raid is: the nearest, or for those whose
    /// blow or cloud takes in several the one with most about it. Not one that's been followed
    /// far from the base.
    fn workers_to_shoot(&self, g: &Game, intel: &Intel, ids: &[u32], at: Pos, hall: Pos) -> Option<Pos> {
        let wide = ids
            .iter()
            .filter_map(|&id| g.world.unit(id))
            .map(|u| {
                let clouds = g.combat_kinds[u.kind].abilities.iter().enumerate().filter(|(i, _)| g.can_use(u.id, *i)).filter_map(|(_, a)| if let AbilityRules::PoisonCloud { radius, .. } = a.rules { Some(radius) } else { None });
                clouds.max().unwrap_or(0).max(self.kinds[u.kind].blast)
            })
            .max()
            .unwrap_or(0);
        let there: Vec<Pos> = intel.seen.iter().filter(|s| self.kinds[s.kind].worker && s.pos.dist(at) < 14 * T && s.pos.dist(hall) < 18 * T).map(|s| s.pos).collect();
        let about = |p: Pos| if wide == 0 { 0 } else { there.iter().filter(|q| q.dist(p) <= wide + T / 2).count() };
        there.iter().copied().min_by_key(|&p| (p.dist(at) / (4 * T) - 2 * about(p) as i64, p.dist(at), intel.frame.key(p)))
    }

    /// A main building that's still going up, and nobody left to build it: shot at if it would
    /// fall soon.
    fn shoot_a_site(&self, g: &mut Game, intel: &Intel, ids: &[u32], hall: Pos, blows: i64) -> bool {
        let site = intel.known.iter().filter(|(_, k)| !g.building_kinds[k.kind].dropoff.is_empty() && middle(g, k).dist(hall) < 2 * T).find_map(|(id, _)| g.building(*id).filter(|b| !b.complete && g.can_see(self.me, Target::Building(*id)) && b.hp <= blows * 20).map(|b| b.id));
        let Some(site) = site else { return false };
        let idle: Vec<u32> = ids.iter().copied().filter(|&id| g.fighter(id).is_some_and(|f| f.order != Order::Attack(Target::Building(site)))).collect();
        if !idle.is_empty() {
            g.order_attack(&idle, Target::Building(site));
        }
        true
    }

    /// Where a raid that's done goes: to the army, if that's out attacking and nearer than home.
    fn raids_way_back(&self, g: &Game, intel: &Intel, at: Pos) -> Pos {
        self.army_out(g).filter(|a| a.dist(at) < intel.home.dist(at)).unwrap_or(intel.home)
    }

    /// Where the army is, if it's out attacking.
    fn army_out(&self, g: &Game) -> Option<Pos> {
        let army: Vec<u32> = self.army.iter().copied().collect();
        self.anchor(g, &army).filter(|_| self.mode == Mode::Attack)
    }

    /// On the way back: over once they're among this side's own again, or can't get any nearer
    /// (then the army calls them in like anyone who's strayed).
    fn bring_raid_home(&mut self, g: &mut Game, intel: &Intel, tick: u64, mut r: Out, ids: &[u32], at: Pos) -> Option<Out> {
        let with_army = self.army_out(g).is_some_and(|a| a.dist(at) < 12 * T);
        let at_home = g.buildings.iter().any(|b| b.owner == self.me && g.building_center(b).dist(at) < 12 * T);
        let mut over = with_army || at_home;
        if !over {
            let left = self.way_left(g, intel, walk(r.no), at);
            match self.walk_to(g, intel, walk(r.no), ids, r.target, None) {
                // (The army's gone on from where it was: after it, unless home's nearer. Two went
                // all the way home from twenty tiles behind it, 2026-12-23.)
                Going::There if r.target != intel.home => {
                    r.target = self.raids_way_back(g, intel, at);
                    r.nearest = (u32::MAX, tick);
                }
                Going::There | Going::NoWay => over = true,
                Going::OnTheWay | Going::Waiting => over = !gets_nearer(&mut r, left, tick),
            }
        }
        if !over {
            return Some(r);
        }
        self.end_walk(walk(r.no));
        self.take_off(ids);
        if with_army {
            self.army.extend(ids.iter().copied());
        } else if at_home {
            self.field.post.out.retain(|id| !ids.contains(id));
        }
        None
    }
}

/// Whether a raid's still getting nearer to where it's going, or has been within `NO_NEARER`
/// seconds. A way that's all at once much longer (the enemy's come across it) is counted from
/// there, twice at most.
fn gets_nearer(r: &mut Out, left: Option<u32>, tick: u64) -> bool {
    if let Some(left) = left {
        if left.saturating_add(10) <= r.nearest.0 {
            r.nearest = (left, tick);
        } else if left > r.nearest.0.saturating_add(150) && r.detours < 2 {
            r.detours += 1;
            r.nearest = (left, tick);
        }
    }
    tick < r.nearest.1 + NO_NEARER * TICKS_PER_SECOND as u64
}

/// The middle of one of the enemy's buildings.
fn middle(g: &Game, k: &crate::intel::Known) -> Pos {
    let bk = &g.building_kinds[k.kind];
    Pos::new(k.x * TILE + bk.w * TILE / 2, k.y * TILE + bk.h * TILE / 2)
}

/// How far a kind of building shoots at what flies, or at what doesn't, if it does.
fn shoots(g: &Game, kind: usize, flies: bool) -> Option<i64> {
    g.building_combat[kind].attacks.iter().filter(|a| a.hits(flies)).map(|a| a.range).max()
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;
    use crate::Bot;

    /// The tile a building of a kind has whose middle is at a place, and that of its twin.
    fn corner(g: &Game, kind: usize, at: Pos) -> (i32, i32) {
        let k = &g.building_kinds[kind];
        Pos::new(at.x - k.w * TILE / 2 + TILE / 2, at.y - k.h * TILE / 2 + TILE / 2).tile()
    }

    /// Puts a building of the enemy's up about a place, and lets a side know of it. Its middle.
    fn put_up(g: &mut Game, b: &mut Bot, kind: usize, at: Pos) -> Pos {
        let (x, y) = corner(g, kind, at);
        let id = g.add_building(kind, 3 - b.player, x, y, true);
        let known = crate::intel::Known { kind, x, y, ready_at: 0 };
        b.intel.known.insert(id, known);
        middle(g, &known)
    }

    fn hall(g: &Game) -> usize {
        g.buildings.iter().find(|b| b.owner == 1).unwrap().kind
    }

    /// So many units of a side's in rows by a place.
    fn some(g: &mut Game, owner: u8, kind: usize, at: Pos, n: i32) -> Vec<u32> {
        (0..n).map(|i| g.spawn_unit(owner, kind, Pos::new(at.x + (i % 5) * TILE, at.y + (i / 5) * TILE))).collect()
    }

    /// The rest of a side's army, standing at its home: tanks, which don't raid.
    fn an_army(g: &mut Game, owner: u8, home: Pos) -> Vec<u32> {
        let tank = kind(g, "siege_tank");
        some(g, owner, tank, Pos::new(home.x - 2 * TILE, home.y + 8 * TILE), 10)
    }

    fn t(b: &Bot) -> &Tactics {
        b.tactics.as_ref().unwrap()
    }

    /// Sends the first side's raid now, whatever the time is.
    fn send(g: &mut Game, b: &mut Bot) -> bool {
        g.step();
        g.see_now();
        b.intel.update(g);
        let tick = g.world.tick;
        let t = b.tactics.as_mut().unwrap();
        t.raids.out = t.send_raid(g, &b.intel, tick);
        t.raids.out.is_some()
    }

    fn on_it(b: &Bot) -> Vec<u32> {
        t(b).jobs.those(|j| matches!(j, Job::Raid(_)))
    }

    /// Plays on with nothing of the first side's but its raid and the small decisions, a second
    /// at a time, until `done` says so or it's been so long. Whether it was done.
    fn play_on(g: &mut Game, b: &mut Bot, seconds: u32, mut done: impl FnMut(&mut Game, &mut Bot) -> bool) -> bool {
        for n in 0..seconds * TICKS_PER_SECOND {
            let tick = g.world.tick;
            if n % TICKS_PER_SECOND == 0 {
                b.intel.update(g);
                let t = b.tactics.as_mut().unwrap();
                t.tidy_jobs(g);
                t.run_raids(g, &b.intel, tick);
                if done(g, b) {
                    return true;
                }
            }
            let t = b.tactics.as_mut().unwrap();
            if n.is_multiple_of(MICRO_EVERY as u32) {
                b.intel.look(g);
                t.raid_looks_out(g, &b.intel);
                t.micro(g, &b.intel);
            }
            if let Some(who) = t.find_a_way(g, &b.intel) {
                t.raid_walks_on(g, &b.intel, who);
            }
            g.step();
        }
        false
    }

    /// The two sides send the same raid turned round: who goes, at which base, and the way they
    /// set off. Of several that would do as well each takes the other's twin.
    #[test]
    fn each_side_sends_the_others_raid_turned_round() {
        for map in EVEN {
            for name in ["vulture", "wraith"] {
                let (mut g, mut bots, twin) = begun(map, [Terran, Terran]);
                let k = kind(&g, name);
                let homes = [bots[0].intel.home, bots[1].intel.home];
                // The riders stand in a row across the way there, two and two as near as each
                // other, on open ground and with room enough that they don't push each other
                // about, with a base to go for on either side. The flyers are in a row that
                // points at the enemy's home, and their two bases are as good as each other to
                // the last tile, on either side of that row: it's a tie. (Where they are is
                // looked for, for the buildings about lie to one side of the row.)
                let h = hall(&g);
                let first = g.buildings.iter().find(|b| b.owner == 2 && b.kind == h).map(|b| (b.x, b.y)).unwrap();
                let flies = g.combat_kinds[k].flies;
                let apart = (g.world.kinds[k].radius * 2 + TILE - 1) / TILE * TILE;
                let row = |d: i64| -> Vec<Pos> {
                    let stand = off(homes[0], homes[1], d, 0);
                    let along = off(Pos::new(0, 0), Pos::new(homes[1].x - homes[0].x, homes[1].y - homes[0].y), 0, 16);
                    let second = off(homes[0], homes[1], d + 2, 0);
                    let at = |from: Pos, n: i64| Pos::new(from.x + (along.x as i64 * n / T) as i32, from.y + (along.y as i64 * n / T) as i32);
                    [stand, second].into_iter().flat_map(|from| (0..6).map(move |i| at(from, (if i % 2 == 0 { 1 } else { -1 }) * (i / 2 * 2 + 1) * apart as i64 / 32))).collect()
                };
                let tanks: Vec<Pos> = (0..10).map(|i| Pos::new(homes[0].x + (i % 5 - 2) * TILE, homes[0].y + (8 + i / 5) * TILE)).collect();
                let layer = &g.world.layers[g.world.kinds[k].layer];
                let around = match flies {
                    true => (0..12).map(|i| 8 * TILE + i * apart).map(|n| Pos::new(homes[1].x - n, homes[1].y - n)).collect(),
                    false => (3..60).map(row).find(|r| r.iter().all(|&p| layer.open_at(p) && layer.open_at(twin(p)) && p.dist(homes[0]) > 4 * T && tanks.iter().all(|t| t.dist(p) > 3 * T))).unwrap(),
                };
                let ids: Vec<u32> = [3usize, 11, 5, 1, 8, 4, 0, 10, 2, 7, 9, 6].map(|i| g.spawn_unit(1, k, around[i])).to_vec();
                for i in [1usize, 9, 0, 2, 7, 10, 5, 3, 8, 4, 6, 11] {
                    g.spawn_unit(2, k, twin(around[i]));
                }
                g.step();
                each_looks(&mut g, &mut bots);
                let known = |(x, y)| crate::intel::Known { kind: h, x, y, ready_at: 0 };
                let bases = match flies {
                    true => {
                        let speed = g.world.kinds[k].speed as i64;
                        let could = |&id: &u32| t(&bots[0]).could_raid(&g, &bots[0].intel, g.world.unit(id).unwrap(), g.fighter(id).unwrap());
                        let from = t(&bots[0]).together(&g, &bots[0].intel, &ids.iter().copied().filter(could).collect::<Vec<_>>()).unwrap().0;
                        let b = &mut bots[0];
                        let (own, intel) = (b.tactics.as_ref().unwrap(), &mut b.intel);
                        let as_far = |two: &[(i32, i32); 2]| {
                            intel.known.extend(two.iter().enumerate().map(|(n, &at)| (9000 + n as u32, known(at))));
                            let way = Way::careful(&g, intel, k, speed, from, Some(from));
                            let far = two.map(|at| way.cost(&g, intel, own.worker_line(&g, intel, middle(&g, &known(at)))));
                            far[0].is_some() && far[0] == far[1]
                        };
                        (24..36).flat_map(|a| (4..10).map(move |b| [(first.0 - a, first.1 - b), (first.0 - b, first.1 - a)])).find(as_far).unwrap()
                    }
                    false => [22, -22].map(|across| corner(&g, h, off(homes[1], homes[0], 48, across))),
                };
                let (w, hh) = (g.building_kinds[h].w, g.building_kinds[h].h);
                for (n, (x, y)) in bases.into_iter().enumerate() {
                    let ends = [Pos::new(x * TILE, y * TILE), Pos::new((x + w) * TILE, (y + hh) * TILE)].map(twin);
                    let far = (ends[0].x.min(ends[1].x) / TILE, ends[0].y.min(ends[1].y) / TILE);
                    bots[0].intel.known.insert(9000 + n as u32, known((x, y)));
                    bots[1].intel.known.insert(9001 - n as u32, known(far));
                }
                // (The rest of each army: after the look, for the flyers are near the other's.)
                for at in tanks {
                    let tank = kind(&g, "siege_tank");
                    g.spawn_unit(1, tank, at);
                    g.spawn_unit(2, tank, twin(at));
                }
                let tick = g.world.tick;
                let sent = [0, 1].map(|i| {
                    let b = &mut bots[i];
                    let t = b.tactics.as_mut().unwrap();
                    let out = t.send_raid(&mut g, &b.intel, tick);
                    t.raids.out = out;
                    t.find_a_way(&g, &b.intel);
                    let ids = on_it(b);
                    let t = b.tactics.as_mut().unwrap();
                    let Some(r) = t.raids.out.clone() else { return None };
                    t.walk_to(&mut g, &b.intel, walk(r.no), &ids, r.target, Some(r.target));
                    let mut at = places(&g, &ids);
                    let mut to: Vec<Pos> = ids.iter().filter_map(|&id| if let Order::Move(p) = g.fighter(id).unwrap().order { Some(p) } else { None }).collect();
                    if i == 0 {
                        at.iter_mut().chain(to.iter_mut()).for_each(|p| *p = twin(*p));
                    }
                    at.sort_by_key(|p| (p.x, p.y));
                    to.sort_by_key(|p| (p.x, p.y));
                    let turned = |p: Pos| if i == 0 { twin(p) } else { p };
                    Some((at, to, turned(r.hall), turned(r.target)))
                });
                assert_eq!(sent[0], sent[1], "{map}: {name}");
                let Some((at, to, ..)) = &sent[0] else { panic!("{map}: no {name}s went") };
                assert!(at.len() == 3 && to.len() == 3, "{map}: three {name}s, and they're off: {sent:?}");
            }
        }
    }

    /// Slow units that the enemy's could hit and keep up with aren't sent, nor anyone that's
    /// hurt, mending or boxed in, nor more than an eighth of the army.
    #[test]
    fn only_those_who_would_get_away_go() {
        let begin = |ours: &str, theirs: &str, n: i32| {
            let (mut g, mut bots, _) = begun("two-fronts", [Terran, Terran]);
            let (a, b) = (kind(&g, ours), kind(&g, theirs));
            let homes = [bots[0].intel.home, bots[1].intel.home];
            let mine = some(&mut g, 1, a, Pos::new(homes[0].x, homes[0].y + 5 * TILE), n);
            // (Seen once, out on the map, by one that's gone since, and so are they.)
            let out = off(homes[0], homes[1], 45, 0);
            let mut seen = some(&mut g, 2, b, out, 4);
            seen.push(g.spawn_unit(1, a, Pos::new(out.x, out.y + 2 * TILE)));
            each_looks(&mut g, &mut bots);
            for id in seen {
                g.world.despawn(id);
                g.fighters.remove(&id);
            }
            g.world.tick += 60 * TICKS_PER_SECOND as u64;
            let [mut b, _] = bots;
            b.intel.look(&g);
            // (Their first base is too far to go to from home: they've a second.)
            let h = hall(&g);
            put_up(&mut g, &mut b, h, off(homes[1], homes[0], 40, -15));
            (g, b, mine)
        };
        let went = |g: &mut Game, b: &mut Bot| {
            assert_eq!(b.intel.roster().count(), 4, "it knows of them");
            let tick = g.world.tick;
            let t = b.tactics.as_mut().unwrap();
            t.raids.out = t.send_raid(g, &b.intel, tick);
            on_it(b)
        };
        let (mut g, mut b, _) = begin("marine", "zergling", 64);
        assert!(went(&mut g, &mut b).is_empty(), "zerglings would catch marines");
        let (mut g, mut b, mine) = begin("vulture", "marine", 30);
        for &id in &mine[..5] {
            g.fighters.get_mut(&id).unwrap().hp /= 2;
        }
        let t = b.tactics.as_mut().unwrap();
        t.mending.extend(&mine[5..7]);
        t.stuck.extend(&mine[7..9]);
        let ids = went(&mut g, &mut b);
        assert!(ids.len() == 3 && ids.iter().all(|id| mine[9..].contains(id)), "as many as it takes to kill a worker a second: {ids:?}");
        let (mut g, mut b, _) = begin("vulture", "marine", 20);
        assert!(went(&mut g, &mut b).is_empty(), "three of twenty are more than an eighth, and two do too little");
        // With the army out two will do; and more may go, if there are enough of them.
        for (n, go) in [(20, 2), (40, 5)] {
            let (mut g, mut b, _) = begin("vulture", "marine", n);
            let t = b.tactics.as_mut().unwrap();
            t.mode = Mode::Attack;
            t.target = Some(b.intel.home);
            assert_eq!(went(&mut g, &mut b).len(), go);
        }
    }

    /// Those who go together are near each other when they set out: one who's far ahead by itself
    /// isn't fetched back for it, and where there are a few ahead it's they who go.
    #[test]
    fn a_raid_sets_out_from_one_place() {
        for ahead in [1, 5] {
            let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
            let [mut b, _] = bots;
            let homes = [b.intel.home, b.intel.enemy_home];
            let rider = kind(&g, "vulture");
            let home = some(&mut g, 1, rider, Pos::new(homes[0].x, homes[0].y + 5 * TILE), 12);
            an_army(&mut g, 1, homes[0]);
            let layer = &g.world.layers[g.world.kinds[rider].layer];
            let at = (30..42).map(|d| off(homes[0], homes[1], d, 0)).find(|&p| (0..5).all(|i| layer.open_at(Pos::new(p.x + i * TILE, p.y)))).unwrap();
            let front = some(&mut g, 1, rider, at, ahead);
            let h = hall(&g);
            put_up(&mut g, &mut b, h, off(homes[1], homes[0], 40, -15));
            assert!(send(&mut g, &mut b));
            let ids = on_it(&b);
            let who = if ahead == 1 { &home } else { &front };
            assert!(ids.len() >= A_PAIR && ids.iter().all(|id| who.contains(id)), "{ahead} ahead: {:?}", places(&g, &ids));
        }
    }

    /// A raid gets to the workers round a tower that's on the short way there, and kills some.
    #[test]
    fn a_raid_goes_round_a_tower() {
        for name in ["vulture", "wraith"] {
            // The way they'd go with nothing on it, and then with a tower in the middle of that.
            let mut tower_at: Option<Pos> = None;
            for with in [false, true] {
                let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
                let [mut b, _] = bots;
                let k = kind(&g, name);
                let flies = g.combat_kinds[k].flies;
                let home = b.intel.home;
                some(&mut g, 1, k, Pos::new(home.x, home.y + 5 * TILE), 12);
                an_army(&mut g, 1, home);
                let tower = (0..g.building_kinds.len()).find(|&b| shoots(&g, b, flies).is_some()).unwrap();
                let reach = shoots(&g, tower, flies).unwrap();
                // (Their second base, which isn't too far with the way round.)
                let h = hall(&g);
                let by = off(b.intel.enemy_home, home, 48, -15);
                let second = put_up(&mut g, &mut b, h, by);
                let miner = g.world.units.iter().find(|u| u.owner == 2).unwrap().kind;
                some(&mut g, 2, miner, Pos::new(second.x + 3 * TILE, second.y), 4);
                if let Some(at) = tower_at.filter(|_| with) {
                    tower_at = Some(put_up(&mut g, &mut b, tower, at));
                }
                // (With the army out: the way round is too long to go from home.)
                let t = b.tactics.as_mut().unwrap();
                (t.mode, t.target) = (Mode::Attack, Some(home));
                assert!(send(&mut g, &mut b), "{name}");
                let workers = |g: &Game| g.world.units.iter().filter(|u| u.owner == 2).count();
                let before = workers(&g);
                let mut been: Vec<Pos> = Vec::new();
                let killed = play_on(&mut g, &mut b, 150, |g, b| {
                    been.extend(places(g, &on_it(b)));
                    workers(g) + 2 <= before
                });
                assert!(killed, "{name}: it's got there: {been:?}");
                match tower_at {
                    None => tower_at = Some(been[been.len() / 2]),
                    Some(at) => {
                        let nearest = been.iter().map(|p| p.dist(at)).min().unwrap();
                        // (Its range is from its edge to theirs.)
                        let reach = reach + g.building_kinds[tower].w as i64 * T / 2 + g.world.kinds[k].radius as i64;
                        assert!(nearest > reach, "{name}: {nearest} of {reach} from the tower");
                    }
                }
            }
        }
    }

    /// At the workers: a defender it can see off soon is shot first and the raid stays; when
    /// those who'd beat it come it's away before they've cost it anyone, to the enemy's other
    /// base, and goes home from there once that's empty.
    #[test]
    fn a_raid_leaves_when_defenders_come_and_goes_on_to_the_next_base() {
        let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
        let [mut b, _] = bots;
        let homes = [b.intel.home, b.intel.enemy_home];
        let (rider, foe) = (kind(&g, "vulture"), kind(&g, "marine"));
        some(&mut g, 1, rider, Pos::new(homes[0].x, homes[0].y + 5 * TILE), 12);
        an_army(&mut g, 1, homes[0]);
        let h = hall(&g);
        let miner = g.world.units.iter().find(|u| u.owner == 2).unwrap().kind;
        let [first, second] = [(40, -15), (30, 22)].map(|(ahead, across)| {
            let at = put_up(&mut g, &mut b, h, off(homes[1], homes[0], ahead, across));
            some(&mut g, 2, miner, Pos::new(at.x + 3 * TILE, at.y), 5);
            at
        });
        // (One's left alone at first, so that they go to the other; and their home always.)
        let sec = TICKS_PER_SECOND as u64;
        let now = g.world.tick;
        b.tactics.as_mut().unwrap().raids.alone.extend([(second, now + 60 * sec), (homes[1], now + 600 * sec)]);
        assert!(send(&mut g, &mut b));
        let sent = on_it(&b);
        let arrived = |b: &Bot| t(b).raids.out.as_ref().is_some_and(|r| r.arrived.is_some());
        assert!(play_on(&mut g, &mut b, 120, |_, b| arrived(b)), "there");
        assert_eq!(t(&b).raids.out.as_ref().unwrap().hall, first);
        // One weak one: seen off.
        let at = places(&g, &sent)[0];
        let one = g.spawn_unit(2, foe, Pos::new(at.x + 5 * TILE, at.y));
        g.fighters.get_mut(&one).unwrap().hp /= 2;
        assert!(play_on(&mut g, &mut b, 10, |g, b| {
            assert!(arrived(b), "it stays for one");
            g.world.unit(one).is_none()
        }));
        // And ten of them.
        let at = places(&g, &sent)[0];
        some(&mut g, 2, foe, Pos::new(at.x + 7 * TILE, at.y - 2 * TILE), 10);
        b.tactics.as_mut().unwrap().raids.alone.retain(|a| a.0 != second);
        assert!(play_on(&mut g, &mut b, 3, |_, b| !arrived(b)), "off again");
        assert_eq!(on_it(&b), sent, "all of them");
        assert!(t(&b).raids.out.as_ref().is_some_and(|r| !r.home && r.hall == second), "to the other base: {:?}", t(&b).raids.out);
        assert!(play_on(&mut g, &mut b, 90, |g, _| g.world.units.iter().filter(|u| u.owner == 2 && u.kind == miner && u.pos.dist(second) < 20 * T).count() == 0), "nobody's left there");
        assert!(play_on(&mut g, &mut b, 90, |_, b| on_it(b).is_empty()), "and home: {:?}", t(&b).raids.out);
        assert!(places(&g, &sent)[0].dist(homes[0]) < 25 * T);
    }

    /// Raiders who've nothing in reach but a building, and shoot at it as anyone would who's
    /// told nothing else, go on to the workers.
    #[test]
    fn raiders_dont_stay_for_a_building() {
        let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
        let [mut b, _] = bots;
        let homes = [b.intel.home, b.intel.enemy_home];
        let rider = kind(&g, "vulture");
        some(&mut g, 1, rider, Pos::new(homes[0].x, homes[0].y + 5 * TILE), 12);
        an_army(&mut g, 1, homes[0]);
        let h = hall(&g);
        let miner = g.world.units.iter().find(|u| u.owner == 2).unwrap().kind;
        let base = put_up(&mut g, &mut b, h, off(homes[1], homes[0], 40, -15));
        let one = g.spawn_unit(2, miner, base);
        assert!(send(&mut g, &mut b));
        let arrived = |b: &Bot| t(b).raids.out.as_ref().is_some_and(|r| r.arrived.is_some());
        assert!(play_on(&mut g, &mut b, 60, |_, b| arrived(b)), "there");
        // (They're by the building, and the worker's a way off on the far side of it.)
        let sent = on_it(&b);
        let at = places(&g, &sent)[0];
        let far = off(base, at, -9, 0);
        let building = g.buildings.iter().find(|b| g.building_center(b) == base).unwrap().id;
        g.order_stop_units(&sent);
        for (n, &id) in sent.iter().enumerate() {
            g.world.unit_mut(id).unwrap().pos = off(base, at, 6, n as i64 - 1);
            g.fighters.get_mut(&id).unwrap().target = Some(Target::Building(building));
        }
        let mut shot_at = false;
        assert!(play_on(&mut g, &mut b, 15, |g, _| {
            shot_at |= sent.iter().any(|&id| g.fighter(id).is_some_and(|f| f.target == Some(Target::Building(building))));
            if let Some(worker) = g.world.unit_mut(one) {
                worker.pos = far;
            }
            g.world.unit(one).is_none()
        }), "they've gone on to the worker");
        assert!(shot_at);
    }

    /// A raid never goes for the base the army's headed for, and leaves it to the army if that
    /// turns to the raid's own while it's on the way.
    #[test]
    fn a_raid_keeps_off_the_armys_target() {
        for armys in [0, 1] {
            let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
            let [mut b, _] = bots;
            let homes = [b.intel.home, b.intel.enemy_home];
            let rider = kind(&g, "vulture");
            some(&mut g, 1, rider, Pos::new(homes[0].x, homes[0].y + 5 * TILE), 16);
            an_army(&mut g, 1, homes[0]);
            let h = hall(&g);
            let bases = [(40, -15), (30, 22)].map(|(ahead, across)| put_up(&mut g, &mut b, h, off(homes[1], homes[0], ahead, across)));
            let t = b.tactics.as_mut().unwrap();
            t.mode = Mode::Attack;
            t.target = Some(bases[armys]);
            assert!(send(&mut g, &mut b));
            let goes = |b: &Bot| self::tests::t(b).raids.out.as_ref().filter(|r| !r.home).map(|r| r.hall);
            assert_eq!(goes(&b), Some(bases[1 - armys]));
            b.tactics.as_mut().unwrap().target = Some(bases[1 - armys]);
            assert!(play_on(&mut g, &mut b, 3, |_, b| goes(b) == Some(bases[armys])), "it's changed over");
        }
    }

    /// A way that's shut is given up within ten seconds, and nobody stands about: the raid's
    /// over, and that base left alone for a while.
    #[test]
    fn a_raid_gives_up_a_way_thats_shut() {
        let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
        let [mut b, _] = bots;
        let homes = [b.intel.home, b.intel.enemy_home];
        let rider = kind(&g, "vulture");
        some(&mut g, 1, rider, Pos::new(homes[0].x, homes[0].y + 5 * TILE), 12);
        an_army(&mut g, 1, homes[0]);
        let h = hall(&g);
        let base = put_up(&mut g, &mut b, h, off(homes[1], homes[0], 40, -15));
        assert!(send(&mut g, &mut b));
        let sent = on_it(&b);
        assert!(!play_on(&mut g, &mut b, 8, |_, _| false));
        // (Held where they are, as those are who are boxed in.)
        let held = places(&g, &sent);
        let since = g.world.tick;
        let hold = |g: &mut Game| {
            for (&id, &at) in sent.iter().zip(&held) {
                g.world.unit_mut(id).unwrap().pos = at;
            }
        };
        assert!(play_on(&mut g, &mut b, 40, |g, b| {
            hold(g);
            t(b).raids.out.as_ref().is_none_or(|r| r.home)
        }));
        assert!(g.world.tick - since <= 13 * TICKS_PER_SECOND as u64, "{} s", (g.world.tick - since) / TICKS_PER_SECOND as u64);
        assert!(t(&b).raids.alone.iter().any(|a| a.0 == base));
        assert!(play_on(&mut g, &mut b, 14, |g, b| {
            hold(g);
            on_it(b).is_empty()
        }), "and it's given up getting home too: the army calls them in");
    }

    /// A raid that's done goes to the army that's out, and after it if it's gone on by the time
    /// they're there.
    #[test]
    fn a_raid_goes_back_to_an_army_thats_gone_on() {
        let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
        let [mut b, _] = bots;
        let homes = [b.intel.home, b.intel.enemy_home];
        let rider = kind(&g, "vulture");
        some(&mut g, 1, rider, Pos::new(homes[0].x, homes[0].y + 5 * TILE), 12);
        let tanks = an_army(&mut g, 1, homes[0]);
        let h = hall(&g);
        put_up(&mut g, &mut b, h, off(homes[1], homes[0], 40, -15));
        assert!(send(&mut g, &mut b));
        let sent = on_it(&b);
        // (They've left home behind, and the army's twenty tiles past where they're told it is.)
        let there = |g: &Game, ahead: i64| {
            let layer = &g.world.layers[g.world.kinds[rider].layer];
            (ahead..ahead + 12).map(|d| off(homes[0], homes[1], d, 0)).find(|&p| layer.open_at(p)).unwrap()
        };
        let (from, was, now) = (there(&g, 16), there(&g, 30), there(&g, 50));
        for (n, &id) in sent.iter().enumerate() {
            g.world.unit_mut(id).unwrap().pos = Pos::new(from.x, from.y + n as i32 * TILE);
        }
        for (n, &id) in tanks.iter().enumerate() {
            g.world.unit_mut(id).unwrap().pos = Pos::new(now.x + (n as i32 % 5 - 2) * TILE, now.y + (n as i32 / 5) * TILE);
        }
        let t = b.tactics.as_mut().unwrap();
        (t.mode, t.target) = (Mode::Attack, Some(homes[1]));
        t.army = tanks.iter().copied().collect();
        let r = t.raids.out.as_mut().unwrap();
        (r.home, r.target) = (true, was);
        let mut nearest = i64::MAX;
        assert!(play_on(&mut g, &mut b, 60, |g, b| {
            nearest = nearest.min(places(g, &sent)[0].dist(was));
            on_it(b).is_empty()
        }), "{:?}", self::tests::t(&b).raids.out);
        assert!(nearest < 6 * T, "they've been where it was");
        assert!(places(&g, &sent).iter().all(|p| p.dist(now) < 16 * T), "and gone on to where it is: {:?}", places(&g, &sent));
        assert!(sent.iter().all(|id| self::tests::t(&b).army.contains(id)), "they're the army's");
    }

    /// On its way a raid goes past what can't keep up without stopping to fight it; and one of
    /// them that's badly hurt goes home, while the other goes on.
    #[test]
    fn a_raid_doesnt_stop_for_what_it_can_pass() {
        let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
        let [mut b, _] = bots;
        let homes = [b.intel.home, b.intel.enemy_home];
        let (rider, slow) = (kind(&g, "vulture"), kind(&g, "marine"));
        some(&mut g, 1, rider, Pos::new(homes[0].x, homes[0].y + 5 * TILE), 12);
        an_army(&mut g, 1, homes[0]);
        let h = hall(&g);
        put_up(&mut g, &mut b, h, off(homes[1], homes[0], 40, -15));
        assert!(send(&mut g, &mut b));
        let sent = on_it(&b);
        assert!(!play_on(&mut g, &mut b, 6, |_, _| false));
        let at = places(&g, &sent)[0];
        for n in 0..4 {
            g.spawn_unit(2, slow, off(at, homes[1], 5 + n, -8));
        }
        let mut fought = false;
        let mut n = 0;
        play_on(&mut g, &mut b, 6, |g, b| {
            fought |= sent.iter().any(|&id| g.fighter(id).is_some_and(|f| f.target.is_some() || matches!(f.order, Order::Attack(_))));
            assert!(t(b).raids.out.as_ref().is_some_and(|r| !r.home && r.off.is_none()));
            n += 1;
            false
        });
        assert!(!fought && n == 6);
        assert!(places(&g, &sent)[0].dist(at) > 6 * T, "they've gone on");
        g.fighters.get_mut(&sent[0]).unwrap().hp /= 5;
        play_on(&mut g, &mut b, 2, |_, _| false);
        assert_eq!(t(&b).jobs.on(HURT_ONES), [sent[0]]);
        assert_eq!(t(&b).jobs.on(Job::Raid(1)), sent[1..]);
        assert_eq!(t(&b).raid_of(sent[0]), Some((true, homes[0])));
        assert!(!t(&b).raids.out.as_ref().unwrap().home);
        assert!(play_on(&mut g, &mut b, 60, |_, b| t(b).jobs.on(HURT_ONES).is_empty()) && g.world.unit(sent[0]).unwrap().pos.dist(homes[0]) < 20 * T, "and it gets there");
    }

    /// A fighter that's hurt as it scouts walks home and isn't the army's till it's there. Then
    /// it waits at the front door like anybody new.
    #[test]
    fn a_hurt_scout_goes_home_before_it_fights_again() {
        let (mut g, bots, _) = begun("two-fronts", [Terran, Terran]);
        let [mut b, _] = bots;
        let homes = [b.intel.home, b.intel.enemy_home];
        let k = kind(&g, "vulture");
        let id = some(&mut g, 1, k, off(homes[0], homes[1], 40, 0), 1)[0];
        an_army(&mut g, 1, off(homes[0], homes[1], 25, 0));
        g.see_now();
        b.intel.update(&g);
        let tactics = b.tactics.as_mut().unwrap();
        tactics.make_scout(&mut g, &b.intel, id).unwrap();
        tactics.own_scouts.insert(id);
        tactics.field.post.out = g.world.units.iter().filter(|u| u.owner == 1).map(|u| u.id).collect();
        g.fighters.get_mut(&id).unwrap().hp /= 3;
        tactics.sent_home(&mut g, &b.intel, id);
        assert!(!t(&b).is_scout(id));
        assert!(!t(&b).fighters(&g).contains(&id), "it's nobody's to order about");
        assert!(play_on(&mut g, &mut b, 40, |g, b| t(b).fighters(g).contains(&id)), "it gets there");
        assert!(g.world.unit(id).unwrap().pos.dist(homes[0]) < 14 * T, "home, and the army's again");
        assert!(!t(&b).field.post.out.contains(&id), "and new at the door");
    }
}
