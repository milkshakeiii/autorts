//! What's threatening home, party by party (from level 5).
//!
//! `Intel::threat` is one place and one strength for everything of the enemy's near this
//! side's buildings: with an enemy at each of two bases it's a point between them where
//! there's nobody, and one scout walking by is a threat the whole army turns round for. It's
//! left as it is, since it says what's seen. Here the same enemies are sorted into parties,
//! by who's near whom, and each party is somebody's to answer:
//!
//! - A small one, next to the army, is seen to by **guards**: a few units, the nearest that
//!   can hit it, a good deal stronger than it is. They stay on it until it's gone. The army goes on
//!   with what it was about.
//! - What's left is the **army's** (`Tactics::army_threat`): of several, one at a time, and it
//!   doesn't turn from one to another unless that's a good deal the stronger.
//! - Guards that get no nearer one or two quick enemies, which do no harm, give up the chase
//!   (`CHASE`), and nobody else takes it up for a while.
//! - The **workers** are told only of a party that's a match for a good part of the army
//!   (`Parties::workers`).

use super::*;
use super::jobs::Need;

/// Two enemies this near each other are of one party, and so is whoever's as near either, in
/// tiles.
const TOGETHER: i64 = 8;
/// An enemy this near one of this side's buildings is at home, in tiles (as `Intel::threat`
/// has it).
const AT_HOME: i64 = 10;
/// A party that's out of sight (or has stepped out of reach of home) is still guarded against
/// for so long, in seconds: one walking along the edge of what's in sight doesn't have its
/// guards sent back and forth.
const LAPSES: u64 = 4;
/// Enemies seen this near a party (in tiles) within so many seconds count with it, though
/// they're not of it: one at the door may be the first of an army.
const ABOUT: i64 = 20;
const LATELY: u64 = 10;
/// A party is small if the army's this many times as strong; one that's guarded already stays
/// small until the army's only so many times as strong. (So at `GUARDS` as strong it's a third
/// of the army that goes at most.)
const SMALL: i64 = 8;
const STILL_SMALL: i64 = 6;
/// Guards are sent until they're this strong for every 10 of the party's strength, and more
/// only once they're down to `TOO_FEW`. (At 1.7 times as strong they'd win, and lose about a
/// fifth of themselves at it; at two and a half times it's a twelfth. Against bot v5 without
/// guards the first won 46% of 168 matches and the second 50% of 224, two points either way:
/// 2026-12-22.)
const GUARDS: i64 = 25;
const TOO_FEW: i64 = 17;
/// Guards come from no farther than this, in seconds' walk. An army that's attacking gives and
/// takes back guards no farther off than this, in tiles.
const GUARDS_WITHIN: i64 = 20;
const FROM_AN_ATTACK: i64 = 24;

/// Guards that haven't got any nearer one or two enemies for so long, in seconds, while those do
/// no harm, let them be for so long. (They ran round the base after a quick scout for minutes.)
const CHASE: u64 = 6;
const LET_BE: u64 = 25;

/// Some of the enemy's near each other, one of them at least at one of this side's bases.
#[derive(Clone, Debug)]
pub(super) struct Party {
    /// Its number: it keeps it as long as it lasts, whoever joins it or leaves.
    pub no: u32,
    pub ids: BTreeSet<u32>,
    /// Where it is: where the one of them stands that's nearest the middle of those at home,
    /// or was a moment ago (so there's always an enemy there).
    pub place: Pos,
    by: u32,
    /// The strength of those of them that are at home, a worker or two counting next to
    /// nothing, and that of the rest: on their way in, or seen with them or near a moment ago.
    pub strength: i64,
    pub behind: i64,
    /// Whether most of its strength flies.
    pub flies: bool,
    pub workers: usize,
    pub others: usize,
    /// When it was last in sight at home.
    pub seen: u64,
    /// Whether guards are seeing to it, where they were last sent, and the strength of those
    /// it's killed: a party that beats its guards isn't sent the same again.
    pub guarded: bool,
    sent_to: Pos,
    cost: i64,
    /// How near its guards have got to it, and when they last got nearer.
    chase: Option<(i64, u64)>,
}

impl Party {
    /// How much there is to beat.
    fn whole(&self) -> i64 {
        self.strength + self.behind + self.cost
    }

    /// Nobody but a worker or two, come to look.
    fn only_looking(&self) -> bool {
        self.others == 0 && self.workers <= 2
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Parties {
    /// The strongest first.
    pub all: Vec<Party>,
    made: u32,
    /// What the army has to answer: where its party is, and how strong all that are the army's
    /// to answer are together. And that party's number.
    pub army: Option<(Pos, i64)>,
    answering: Option<u32>,
    /// What the workers have to answer: where, and how strong.
    pub workers: Vec<(Pos, i64)>,
    /// Enemies that were chased in vain, and until when they're let be.
    let_be: BTreeMap<u32, u64>,
}

impl Parties {
    /// Whether an enemy is of a party that guards are seeing to.
    pub(super) fn guarded(&self, enemy: u32) -> bool {
        self.all.iter().any(|p| p.guarded && p.ids.contains(&enemy))
    }

    pub(super) fn get(&self, no: u32) -> Option<&Party> {
        self.all.iter().find(|p| p.no == no)
    }

    /// One of the guards on a party has died.
    pub(super) fn cost_a_guard(&mut self, no: u32, strength: i64) {
        if let Some(p) = self.all.iter_mut().find(|p| p.no == no) {
            p.cost += strength;
        }
    }

    pub(super) fn says(&self, read: impl Fn(Pos) -> Pos) -> String {
        let all: Vec<_> = self.all.iter().map(|p| (p.no, &p.ids, read(p.place), (p.strength, p.behind, p.cost), p.flies, p.seen, p.guarded.then(|| read(p.sent_to)))).collect();
        format!("parties {all:?}, the army's {:?} ({:?}), the workers' {:?}", self.army.map(|a| (read(a.0), a.1)), self.answering, self.workers.iter().map(|a| (read(a.0), a.1)).collect::<Vec<_>>())
    }
}

/// An enemy, for sorting into parties.
struct Foe {
    id: u32,
    pos: Pos,
    power: i64,
    flies: bool,
    worker: bool,
    home: bool,
    /// In sight, and not only remembered from a moment ago.
    seen: bool,
}

impl Tactics {
    /// What the army has to answer at home: where, and how strong. (Below level 5 it's
    /// everything that's seen there.)
    pub(crate) fn army_threat(&self, intel: &Intel) -> Option<(Pos, i64)> {
        if self.own5() { self.parties.army } else { intel.threat }
    }

    /// Where a guard is sent, if a unit is one.
    pub(super) fn guards_at(&self, id: u32) -> Option<Pos> {
        let Some(Job::Guard(no)) = self.jobs.of(id) else { return None };
        self.parties.get(no).map(|p| p.sent_to)
    }

    /// How the enemy's parties at home stand, for working on them.
    pub fn describe_parties(&self) -> String {
        self.parties.all.iter().map(|p| format!("{} of {}{} at {:?}{}", p.ids.len(), p.strength, if p.behind > 0 { format!("+{}", p.behind) } else { String::new() }, p.place.tile(), if p.guarded { format!(" guarded by {}", self.jobs.on(Job::Guard(p.no)).len()) } else { String::new() })).collect::<Vec<_>>().join(", ")
    }

    /// Sorts the enemies at home into parties, once a second, before anybody's given a job.
    /// Who guards against which is as it was; what's the army's and the workers' to answer is
    /// settled by that, and again once guards have been sent (`send_guards`).
    pub(super) fn sort_parties(&mut self, g: &Game, intel: &Intel, tick: u64) {
        let found = self.groups(g, intel, tick);
        let old = std::mem::take(&mut self.parties.all);
        // A party that was there a second ago is the one that has most of its units now.
        let mut shared: Vec<(usize, usize, usize)> = Vec::new();
        for (i, p) in old.iter().enumerate() {
            for (j, q) in found.iter().enumerate() {
                let n = p.ids.intersection(&q.ids).count();
                if n > 0 {
                    shared.push((n, i, j));
                }
            }
        }
        // (Both lists have the strongest first: of two as good, that one.)
        shared.sort_by_key(|&(n, i, j)| (std::cmp::Reverse(n), i, j));
        let mut from: Vec<Option<usize>> = vec![None; found.len()];
        for (_, i, j) in shared {
            if from[j].is_none() && !from.contains(&Some(i)) {
                from[j] = Some(i);
            }
        }
        let kept: Vec<usize> = from.iter().flatten().copied().collect();
        let mut all: Vec<Party> = Vec::new();
        for (mut q, i) in found.into_iter().zip(&from) {
            match i.map(|i| &old[i]) {
                Some(p) => {
                    (q.no, q.guarded, q.sent_to, q.cost, q.chase) = (p.no, p.guarded, p.sent_to, p.cost, p.chase);
                }
                None => {
                    self.parties.made += 1;
                    q.no = self.parties.made;
                }
            }
            all.push(q);
        }
        // One that's gone out of sight is remembered a little while, unless all of it was seen
        // to die, or is with another party now. (Its guards would have stood by where it was
        // for those few seconds, while others were sent at the one it had joined.)
        let gone = |p: &Party| p.ids.iter().all(|id| !intel.remembers(*id) || all.iter().any(|q| q.ids.contains(id)));
        let lapsed: Vec<Party> = old
            .into_iter()
            .enumerate()
            .filter(|(i, p)| !kept.contains(i) && tick < p.seen + LAPSES * TICKS_PER_SECOND as u64 && !gone(p))
            .map(|(_, p)| Party { strength: 0, behind: p.whole() - p.cost, ..p })
            .collect();
        all.extend(lapsed);
        self.parties.all = all;
        self.settle(g, intel, tick);
    }

    /// The enemies at home and those with them, in groups, the strongest first: each within
    /// `TOGETHER` tiles of another of its group. (Whoever's near whom is the same whatever
    /// order they're gone through in.)
    fn groups(&self, g: &Game, intel: &Intel, tick: u64) -> Vec<Party> {
        let halls: Vec<Pos> = g.buildings.iter().filter(|b| b.owner == self.me).map(|b| g.building_center(b)).collect();
        let home = |p: Pos| halls.iter().any(|h| h.dist(p) < AT_HOME * T);
        let mut foes: Vec<Foe> = intel.seen.iter().filter(|s| intel.power[s.kind] > 0).map(|s| Foe { id: s.id, pos: s.pos, power: s.power, flies: s.flies, worker: self.kinds[s.kind].worker, home: home(s.pos), seen: true }).collect();
        if !foes.iter().any(|f| f.home) {
            return Vec::new();
        }
        // (With who was in sight a moment ago: a few come to the door may have an army behind them.)
        for m in intel.roster().filter(|m| m.placed && m.tick < tick && m.tick + 5 * TICKS_PER_SECOND as u64 >= tick) {
            if !foes.iter().any(|f| f.id == m.id) {
                foes.push(Foe { id: m.id, pos: m.pos, power: intel.power[m.kind], flies: g.combat_kinds[m.kind].flies, worker: false, home: false, seen: false });
            }
        }
        let mut left: Vec<usize> = (0..foes.len()).collect();
        let mut out: Vec<Party> = Vec::new();
        while let Some(first) = left.pop() {
            let mut group = vec![first];
            let mut i = 0;
            while i < group.len() {
                let at = foes[group[i]].pos;
                left.retain(|&f| {
                    let near = foes[f].pos.dist2(at) <= (TOGETHER * T).pow(2);
                    if near {
                        group.push(f);
                    }
                    !near
                });
                i += 1;
            }
            let group: Vec<&Foe> = group.iter().map(|&f| &foes[f]).collect();
            let Some(middle) = intel.frame.mean(group.iter().filter(|f| f.home).map(|f| f.pos)) else { continue };
            // (A worker's no danger to anybody: one unit sees one off, or two. Three or more have
            // come to fight, and count for what they are.)
            let workers = group.iter().filter(|f| f.worker).count();
            let counts = |f: &Foe| if f.worker && workers <= 2 { 1 } else { f.power };
            let sum = |which: &dyn Fn(&Foe) -> bool| -> i64 { group.iter().filter(|f| which(f)).map(|f| counts(f)).sum() };
            // The one it goes by is the same as a second ago, as long as that one's still about
            // as near the middle as any.
            let lately = LATELY * TICKS_PER_SECOND as u64;
            let nearest = group.iter().filter(|f| f.home).min_by_key(|f| (f.pos.dist(middle), f.pos.dist(self.home), intel.frame.key(f.pos))).unwrap();
            let by = group.iter().filter(|f| f.home && self.parties.all.iter().any(|p| p.by == f.id) && f.pos.dist(middle) <= nearest.pos.dist(middle) + 3 * T).min_by_key(|f| (f.pos.dist(middle), f.pos.dist(self.home), intel.frame.key(f.pos))).unwrap_or(nearest);
            let about: i64 = intel.roster().filter(|m| m.placed && m.tick + lately >= tick && m.pos.dist(by.pos) < ABOUT * T && !group.iter().any(|f| f.id == m.id)).map(|m| intel.power[m.kind]).sum();
            out.push(Party {
                no: 0,
                ids: group.iter().map(|f| f.id).collect(),
                place: by.pos,
                by: by.id,
                strength: sum(&|f| f.home),
                behind: sum(&|f| !f.home) + about,
                flies: sum(&|f| f.flies) * 2 > sum(&|_| true),
                workers,
                others: group.iter().filter(|f| !f.worker && f.seen).count(),
                seen: tick,
                guarded: false,
                sent_to: by.pos,
                cost: 0,
                chase: None,
            });
        }
        out.sort_by_key(|p| (std::cmp::Reverse(p.whole()), intel.frame.key(p.place)));
        out
    }

    /// Settles what's the army's to answer and what's the workers'.
    fn settle(&mut self, g: &Game, intel: &Intel, tick: u64) {
        let all = self.at_home(g);
        let strength = power(g, intel, &all);
        // (What none of them can hit isn't theirs: an army that follows a flier about without
        // being able to touch it only looks foolish.)
        let hits = |flies: bool| all.iter().filter_map(|&id| g.world.unit(id)).any(|u| self.can_hit(g, u.kind, flies));
        let hits = [hits(false), hits(true)];
        let here = |p: &&Party| p.seen == tick && !p.guarded && !p.only_looking() && !self.let_be(g, intel, p, tick);
        // (The one it's on is still there for a moment once it's out of sight, as it is for its
        // guards; and what's seen with one, or behind it, counts as much as what's at the door.
        // The other way a besieged army turned round to another base more than twice a minute,
        // most often from a party that was still there to one no bigger: 2026-12-23.)
        let still = |p: &Party| Some(p.no) == self.parties.answering && !p.guarded && tick < p.seen + LAPSES * TICKS_PER_SECOND as u64;
        let theirs: Vec<&Party> = self.parties.all.iter().filter(|p| here(p) || still(p)).filter(|p| hits[p.flies as usize]).collect();
        // It keeps to the one it's on until that's gone, or another's half as strong again.
        let most = theirs.iter().max_by_key(|p| (p.strength + p.behind, std::cmp::Reverse(intel.frame.key(p.place)))).copied();
        let on = theirs.iter().find(|p| Some(p.no) == self.parties.answering).copied();
        let one = match (on, most) {
            (Some(on), Some(most)) if (most.strength + most.behind) * 2 <= (on.strength + on.behind) * 3 => Some(on),
            (_, most) => most,
        };
        let army = one.map(|p| (p.place, theirs.iter().map(|p| p.strength).sum()));
        let answering = one.map(|p| p.no);
        // The workers stay at work for anything of a quarter of the army's strength or less: the
        // army sees to it. v4's miners all left their work for one enemy, to fight it or to run
        // to the farthest base. (With this alone bot v5 beat itself without it in 59% of 112
        // matches, three points either way, and gathered 13% more: 2026-12-22.) They're told of
        // every party that's more, the army's first: those at another base mined on as they were
        // killed.
        let mut each: Vec<&Party> = self.parties.all.iter().filter(here).filter(|p| p.strength * 4 > strength).collect();
        each.sort_by_key(|p| (Some(p.no) != answering, std::cmp::Reverse(p.strength), intel.frame.key(p.place)));
        let workers = each.into_iter().map(|p| (p.place, p.strength)).collect();
        self.parties.army = army;
        self.parties.answering = answering;
        self.parties.workers = workers;
    }

    /// What the workers near the party the army's answering do, when it's too much for those
    /// who are there: `want` of them would make it even and more. They join in if a fight tried
    /// a second ago, with those who'd join, is won, or costs the enemy as much as this side. If
    /// not they work on, or get away to another base if there is one.
    ///
    /// (It went by how strong each side was on paper, and with nowhere to run to everybody
    /// fought whatever came of it. Ten were called out against two whose shots burst, and were
    /// dead in five seconds for one of them; against bot rush that lost 5 matches in a hundred,
    /// under three either way, 2026-12-23.)
    pub(super) fn workers_tried(&mut self, g: &mut Game, intel: &Intel, at: Pos, near: &[u32], want: usize, away: Option<Pos>) {
        self.fighting_workers.retain(|id| g.world.unit(*id).is_some());
        self.fleeing_workers.retain(|id| g.world.unit(*id).is_some());
        let mut near: Vec<u32> = near.iter().copied().filter(|id| !self.fighting_workers.contains(id)).collect();
        near.sort_by_key(|&id| g.world.unit(id).map(|u| (u.pos.dist(at), intel.frame.key(u.pos))));
        // (Those already fighting here, and not at another base.)
        let here = |id: &u32| g.world.unit(*id).is_some_and(|u| self.parties.workers.iter().all(|o| o.0.dist(u.pos) >= at.dist(u.pos)));
        let mut fighting: BTreeSet<u32> = self.fighting_workers.iter().copied().filter(here).collect();
        // (And an answer about one base is none about another, when the army's turned from the
        // one to the other since.)
        let (asked, asked_at) = self.workers_asked;
        let answer = self.answer(Q::Workers).filter(|_| asked_at.dist(at) < 14 * T);
        // (Those who are out stay out unless it's going badly: they'd be shot in the back.)
        let enough = if fighting.is_empty() { 100 } else { 80 };
        let worth = if want == 0 { Some(false) } else { answer.map(|p| p.wins() || p.worth_it(enough)) };
        if worth == Some(true) {
            let join: Vec<u32> = near.drain(..asked.min(near.len())).collect();
            if !join.is_empty() {
                order_to(g, (self.level, self.home), &join, at, true);
                self.fleeing_workers.retain(|id| !join.contains(id));
                self.fighting_workers.extend(join.iter().copied());
                fighting.extend(join);
            }
        } else if worth == Some(false) {
            for id in std::mem::take(&mut fighting) {
                self.fighting_workers.remove(&id);
                g.resume_work(id);
            }
            let run: Vec<u32> = near.iter().copied().filter(|id| away.is_some() && !self.fleeing_workers.contains(id)).collect();
            if let Some(safe) = away.filter(|_| !run.is_empty()) {
                order_to(g, (self.level, self.home), &run, safe, false);
                // Invisible, if they can be.
                for &id in &run {
                    self.hide(g, id);
                }
                self.fleeing_workers.extend(run);
            }
        }
        // Those who have finished their target go for the next.
        let idle: Vec<u32> = fighting.iter().copied().filter(|&id| g.fighter(id).is_some_and(|f| f.order == Order::Idle && f.target.is_none())).collect();
        if !idle.is_empty() {
            order_to(g, (self.level, self.home), &idle, at, true);
        }
        // And now, for the next second.
        let joining = want.saturating_sub(fighting.len()).min(near.len());
        self.workers_asked = (joining, at);
        if want == 0 || fighting.len() + joining == 0 {
            return;
        }
        let mut ids = self.at_home(g);
        ids.extend(fighting);
        ids.extend(near.iter().take(joining));
        let sides = (self.side_of(g, intel, &ids, at, 14 * T), self.enemy_near(g, intel, at, 14 * T));
        if !sides.0.units.is_empty() && !sides.1.units.is_empty() {
            self.ask(Q::Workers, g, &sides, 15, false);
        }
    }

    /// Whether a party was chased in vain a moment ago, and does no harm where it is.
    fn let_be(&self, g: &Game, intel: &Intel, p: &Party, tick: u64) -> bool {
        p.ids.iter().all(|id| self.parties.let_be.get(id).is_some_and(|until| tick < *until)) && harmless(g, intel, p)
    }

    /// Whether the guards on one or two enemies have been after them for some time and got no
    /// nearer. (Nearer by half a tile, or near enough to hit them, is getting somewhere.)
    fn in_vain(&mut self, g: &Game, intel: &Intel, i: usize, on: &[u32], tick: u64) -> bool {
        let p = &self.parties.all[i];
        if p.ids.len() > 2 || p.seen != tick || on.is_empty() {
            return false;
        }
        let near = on.iter().filter_map(|&id| g.world.unit(id)).map(|u| {
            let range = g.combat_kinds[u.kind].attacks.iter().filter(|a| a.hits(p.flies)).map(|a| a.range).max().unwrap_or(0);
            (u.pos.dist(p.place) - range - T).max(0)
        });
        let near = near.min().unwrap_or(0);
        // (The time's counted from when it last did any harm, too: one that shoots at a worker
        // every few seconds isn't let be between two shots.)
        let (best, since) = match p.chase {
            Some((best, since)) if near > 0 && near + T / 2 > best && harmless(g, intel, p) => (best, since),
            _ => (near, tick),
        };
        let vain = tick > since + CHASE * TICKS_PER_SECOND as u64;
        self.parties.all[i].chase = Some((best, since));
        vain
    }

    /// Whether a kind can hit what flies, or what doesn't: itself, or in the form it fights in.
    pub(super) fn can_hit(&self, g: &Game, kind: usize, flies: bool) -> bool {
        let hits = |k: usize| g.combat_kinds[k].attacks.iter().any(|a| a.hits(flies));
        hits(kind) || self.kinds[kind].deploys_to.is_some_and(hits)
    }

    /// Sends guards at the small parties, once a second, after the scouts and the raids have
    /// who they need.
    pub(super) fn send_guards(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        let strength = power(g, intel, &self.at_home(g));
        let small = |p: &Party| p.whole() * if p.guarded { STILL_SMALL } else { SMALL } <= strength;
        // Whoever was on a party that isn't there any more can be asked for again: the one it's
        // joined is likely the nearest to them.
        let mut gone = self.jobs.those(|j| matches!(j, Job::Guard(no) if self.parties.get(no).is_none()));
        self.take_off(&gone);
        // (One that's attacked something isn't let be any longer. It was again as soon as it had
        // got its breath back, and guards were called off it and sent at it by turns.)
        let struck: BTreeSet<u32> = self.parties.all.iter().filter(|p| !harmless(g, intel, p)).flat_map(|p| p.ids.iter().copied()).collect();
        self.parties.let_be.retain(|id, until| tick < *until && !struck.contains(id));
        // (With a real attack on, nobody's sent off after stragglers.)
        let big: i64 = self.parties.all.iter().filter(|p| !small(p)).map(|p| p.strength).sum();
        for i in 0..self.parties.all.len() {
            let p = self.parties.all[i].clone();
            let job = Job::Guard(p.no);
            let mut on = self.jobs.on(job);
            let mut enough = small(&p) && big * 3 <= strength && !self.let_be(g, intel, &p, tick);
            if enough && self.in_vain(g, intel, i, &on, tick) {
                self.parties.let_be.extend(p.ids.iter().map(|&id| (id, tick + LET_BE * TICKS_PER_SECOND as u64)));
                self.parties.all[i].chase = None;
                enough = false;
            }
            let had = power(g, intel, &on);
            if enough && had * 10 < p.whole() * TOO_FEW && p.seen == tick {
                let wanted = (p.whole() * GUARDS / 10).max(1);
                let need = Need { to: p.place, within: GUARDS_WITHIN, strength: wanted - had, count: usize::MAX };
                let more = self.who_could(g, intel, job, &need, |u, f| {
                    // (Not one that has to dig in or set up before it can fight.)
                    g.combat_kinds[u.kind].attacks.iter().any(|a| a.hits(p.flies))
                        && f.hp * 2 >= g.max_hp(u.kind)
                        // (An army that's attacking isn't thinned from across the map.)
                        && (self.mode != Mode::Attack || !self.army.contains(&u.id) || u.pos.dist(p.place) < FROM_AN_ATTACK * T)
                });
                self.put_on(g, intel, job, &more);
                on.extend(more);
                // Fewer than it takes aren't sent at all: then it's the army's.
                enough = power(g, intel, &on) >= if p.guarded { p.whole() } else { wanted };
            }
            enough &= !on.is_empty();
            if !enough {
                self.take_off(&on);
                // (Taken out of an army that's attacking and let go again at once, some of them.)
                gone.extend(&on);
            }
            let moved = p.place.dist(p.sent_to) > 3 * T || !p.guarded;
            let q = &mut self.parties.all[i];
            q.guarded = enough;
            if moved {
                q.sent_to = p.place;
            }
            let to = q.sent_to;
            if enough {
                self.send(g, &on, to, 2 * T);
            }
        }
        // Whoever's on no party now is the army's again.
        gone.retain(|&id| self.jobs.of(id).is_none());
        // (An attack that's still near takes them along: waiting at home with the reserve they'd
        // be missing from it.)
        if self.mode == Mode::Attack {
            let army: Vec<u32> = self.army.iter().copied().collect();
            if let Some(at) = self.anchor(g, &army) {
                self.army.extend(gone.into_iter().filter(|&id| g.world.unit(id).is_some_and(|u| self.kinds[u.kind].fighter && u.pos.dist(at) < FROM_AN_ATTACK * T)));
            }
        }
        self.settle(g, intel, tick);
    }
}

/// Whether none of a party that's in sight has just attacked anything.
fn harmless(g: &Game, intel: &Intel, p: &Party) -> bool {
    intel.seen.iter().filter(|s| p.ids.contains(&s.id)).all(|s| g.fighter(s.id).is_none_or(|f| f.cooldowns.iter().all(|&c| c == 0)))
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    /// Puts so many of a side's units in a row at a place, half a tile from each other.
    fn row(g: &mut Game, owner: u8, kind: usize, at: impl Fn(i32) -> Pos, n: i32) -> Vec<u32> {
        (0..n).map(|i| g.spawn_unit(owner, kind, at(i))).collect()
    }

    /// Both sides' parties and jobs for one second, as `decide5` has them (with no scout and
    /// no raid sent).
    fn settle_both(g: &mut Game, bots: &mut [crate::Bot; 2]) {
        each_looks(g, bots);
        let tick = g.world.tick;
        for b in bots.iter_mut() {
            let t = b.tactics.as_mut().unwrap();
            t.tidy_jobs(g);
            t.sort_parties(g, &b.intel, tick);
            t.send_guards(g, &b.intel, tick);
        }
    }

    /// Enemies at two bases are two parties, each where one of them stands and not at a point
    /// between the bases; the army answers the stronger, and stays with it until the other's
    /// half as strong again. The same from both ends of the map.
    #[test]
    fn enemies_at_two_bases_are_two_parties() {
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [0, 0]);
            let marine = kind(&g, "marine");
            let homes = [bots[0].intel.home, bots[1].intel.home];
            // A second main building for each, thirty tiles from the first.
            let hall = g.buildings.iter().find(|b| b.owner == 1).unwrap().kind;
            let (hw, hh) = (g.building_kinds[hall].w, g.building_kinds[hall].h);
            let at = off(homes[0], homes[1], 30, 0).tile();
            g.add_building(hall, 1, at.0, at.1, true);
            let far = twin(Pos::new((at.0 + hw) * TILE, (at.1 + hh) * TILE));
            let far = if twin(homes[0]).y == homes[0].y { (far.x / TILE, at.1) } else { (far.x / TILE, far.y / TILE) };
            g.add_building(hall, 2, far.0, far.1, true);
            let second = Pos::new(at.0 * TILE + hw * TILE / 2, at.1 * TILE + hh * TILE / 2);
            // Four at the first base and three at the second.
            let by_first = |i: i32| Pos::new(homes[0].x + 5 * TILE + 37, homes[0].y + (i - 1) * TILE + 11);
            let by_second = |i: i32| Pos::new(second.x + 3 * TILE + 5, second.y + (i - 2) * TILE / 2 + 7);
            row(&mut g, 2, marine, by_first, 4);
            row(&mut g, 1, marine, |i| twin(by_first(i)), 4);
            row(&mut g, 2, marine, by_second, 3);
            row(&mut g, 1, marine, |i| twin(by_second(i)), 3);
            settle_both(&mut g, &mut bots);
            let answer = |bots: &[crate::Bot; 2], i: usize| bots[i].tactics.as_ref().unwrap().parties.army.unwrap();
            for (i, b) in bots.iter().enumerate() {
                let p = &b.tactics.as_ref().unwrap().parties;
                assert_eq!(p.all.iter().map(|p| p.ids.len()).collect::<Vec<_>>(), vec![4, 3], "{map}, side {}: {:?}", i + 1, p.all);
                for q in &p.all {
                    assert!(q.ids.iter().any(|&id| g.world.unit(id).unwrap().pos == q.place), "{map}: there's one of them where the party is");
                }
            }
            assert_eq!(twin(answer(&bots, 0).0), answer(&bots, 1).0, "{map}: the same one from both ends");
            assert_eq!(answer(&bots, 0).0.dist(homes[0]) < 8 * T, true, "{map}: the stronger");
            // Two more at the second base, five against four: it stays with the first.
            row(&mut g, 2, marine, |i| by_second(i + 3), 2);
            row(&mut g, 1, marine, |i| twin(by_second(i + 3)), 2);
            settle_both(&mut g, &mut bots);
            assert!(answer(&bots, 0).0.dist(homes[0]) < 8 * T, "{map}: five aren't half as strong again as four");
            assert_eq!(twin(answer(&bots, 0).0), answer(&bots, 1).0, "{map}");
            // And two more, seven against four: it goes there.
            row(&mut g, 2, marine, |i| by_second(i + 5), 2);
            row(&mut g, 1, marine, |i| twin(by_second(i + 5)), 2);
            settle_both(&mut g, &mut bots);
            assert!(answer(&bots, 0).0.dist(second) < 8 * T, "{map}: seven are: {:?}", bots[0].tactics.as_ref().unwrap().parties);
            assert_eq!(twin(answer(&bots, 0).0), answer(&bots, 1).0, "{map}");
        }
    }

    /// A party the army's on its way to that's out of sight for a moment is still the one it's
    /// answering, and one that's about to come over the edge of the base counts with all it has.
    /// (Besieged, an army turned round between two parties more than twice a minute.)
    #[test]
    fn a_party_out_of_sight_for_a_moment_is_still_answered() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let marine = kind(&g, "marine");
        let home = bots[0].intel.home;
        for i in 0..6 {
            g.spawn_unit(1, marine, Pos::new(home.x + i * TILE, home.y));
        }
        let first = row(&mut g, 2, marine, |i| Pos::new(home.x + (i - 2) * TILE, home.y - 8 * TILE), 6);
        settle_both(&mut g, &mut bots);
        let answered = |bots: &[crate::Bot; 2]| bots[0].tactics.as_ref().unwrap().parties.answering;
        let one = answered(&bots).expect("the six are the army's");
        // Four more come from the other side, and then nobody sees the six for a second or two.
        row(&mut g, 2, marine, |i| Pos::new(home.x + (i - 2) * TILE, home.y + 8 * TILE), 4);
        g.world.tick += TICKS_PER_SECOND as u64;
        settle_both(&mut g, &mut bots);
        assert_eq!(answered(&bots), Some(one));
        let hide = |g: &mut Game, bots: &mut [crate::Bot; 2], seconds: u64| {
            g.world.tick += seconds * TICKS_PER_SECOND as u64;
            each_looks(g, bots);
            bots[0].intel.seen.retain(|s| !first.contains(&s.id));
            let tick = g.world.tick;
            let b = &mut bots[0];
            b.tactics.as_mut().unwrap().sort_parties(g, &b.intel, tick);
        };
        hide(&mut g, &mut bots, 1);
        assert_eq!(answered(&bots), Some(one), "a second out of sight");
        hide(&mut g, &mut bots, LAPSES + 1);
        assert!(answered(&bots).is_some_and(|no| no != one), "and gone after {LAPSES}: {:?}", bots[0].tactics.as_ref().unwrap().parties);
    }

    /// The few of an attacking army that can hit what's at home, if they're too few to beat it,
    /// aren't sent, and are in the army still.
    #[test]
    fn too_few_to_guard_stay_in_the_army() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (vulture, marine, wraith) = (kind(&g, "vulture"), kind(&g, "marine"), kind(&g, "wraith"));
        let home = bots[0].intel.home;
        let at = |i: i32| Pos::new(home.x + (i % 6 - 3) * TILE, home.y + (6 + i / 6) * TILE);
        let mut ids: Vec<u32> = (0..20).map(|i| g.spawn_unit(1, vulture, at(i))).collect();
        ids.extend((20..22).map(|i| g.spawn_unit(1, marine, at(i))));
        g.spawn_unit(2, wraith, Pos::new(home.x, home.y - 6 * TILE));
        each_looks(&mut g, &mut bots);
        let tick = g.world.tick;
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        (t.mode, t.army) = (Mode::Attack, ids.iter().copied().collect());
        t.tidy_jobs(&g);
        t.sort_parties(&g, intel, tick);
        assert_eq!(t.parties.all.len(), 1, "{:?}", t.parties.all);
        t.send_guards(&mut g, intel, tick);
        assert!(t.jobs.those(|j| matches!(j, Job::Guard(_))).is_empty(), "two Marines are too few");
        assert_eq!(t.army.len(), 22, "and they're in the army still");
    }

    /// One enemy at a base is seen to by the nearest of the army that can hit it, rather more
    /// than it takes, and the army isn't told of it. Which of two as near goes is each other's
    /// twin at the two ends of the map. When it's dead they're the army's again.
    #[test]
    fn a_few_guards_see_to_one_enemy() {
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [0, 0]);
            let (marine, zealot) = (kind(&g, "marine"), kind(&g, "firebat"));
            let homes = [bots[0].intel.home, bots[1].intel.home];
            let foe = Pos::new(homes[0].x, homes[0].y + 8 * TILE);
            // The army in pairs, one of each pair as far to one side of the enemy as the other
            // is to the other, twelve tiles off and farther; and they were made in an order
            // that has nothing to do with where they stand.
            let spots: Vec<Pos> = (0..6).flat_map(|i| [-1, 1].map(|s| Pos::new(foe.x + s * (12 + i) * TILE, foe.y))).collect();
            let mut mine = [Vec::new(), Vec::new()];
            for i in [7usize, 2, 11, 0, 5, 8, 1, 10, 3, 6, 9, 4] {
                mine[0].push(g.spawn_unit(1, marine, spots[i]));
                mine[1].push(g.spawn_unit(2, marine, twin(spots[i])));
            }
            let theirs = [g.spawn_unit(2, zealot, foe), g.spawn_unit(1, zealot, twin(foe))];
            settle_both(&mut g, &mut bots);
            let guards = [0, 1].map(|i| {
                let t = bots[i].tactics.as_ref().unwrap();
                assert!(t.parties.army.is_none() && t.parties.workers.is_empty(), "{map}: nobody else is told: {:?}", t.parties);
                assert_eq!(t.parties.all.len(), 1, "{map}: {:?}", t.parties.all);
                assert!(t.parties.guarded(theirs[i]));
                let ids = t.jobs.those(|j| matches!(j, Job::Guard(_)));
                let (party, sent) = (&t.parties.all[0], power(&g, &bots[i].intel, &ids));
                assert!(ids.iter().all(|id| mine[i].contains(id)) && sent >= party.strength && ids.len() <= 5, "{map}: {} guards of {sent} for {}", ids.len(), party.strength);
                assert!(t.fighters(&g).iter().all(|id| !ids.contains(id)), "{map}: a guard isn't the army's");
                ids
            });
            let mut at = [places(&g, &guards[0]).into_iter().map(twin).collect::<Vec<_>>(), places(&g, &guards[1])];
            for a in &mut at {
                a.sort_by_key(|p| (p.x, p.y));
            }
            assert_eq!(at[0], at[1], "{map}: the two sides' guards are each other's twins");
            // It's played out: the enemy dies and the guards are the army's again, and never
            // did more than half the army go.
            let mut most = 0;
            for _ in 0..40 * TICKS_PER_SECOND {
                crate::matches::step(&mut g, &mut bots);
                most = most.max(bots[0].tactics.as_ref().unwrap().jobs.those(|j| matches!(j, Job::Guard(_))).len());
            }
            assert!(theirs.iter().all(|&id| g.world.unit(id).is_none()), "{map}: seen off");
            assert!(most <= 6, "{map}: {most} guards at once");
            for b in &bots {
                assert!(b.tactics.as_ref().unwrap().jobs.those(|j| matches!(j, Job::Guard(_))).is_empty(), "{map}: and they're back");
            }
        }
    }

    /// A worker or two come to look are nothing to leave work for; three have come to fight, and
    /// with no army it's the workers who answer. (A worker rush went unanswered in a trial that
    /// left workers out altogether.)
    #[test]
    fn a_worker_rush_is_the_workers_to_answer() {
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [0, 0]);
            let worker = g.world.units[0].kind;
            let home = bots[0].intel.home;
            let at = |i: i32| Pos::new(home.x + 6 * TILE, home.y + i * TILE + 9);
            for i in 0..2 {
                g.spawn_unit(2, worker, at(i));
                g.spawn_unit(1, worker, twin(at(i)));
            }
            settle_both(&mut g, &mut bots);
            for b in &bots {
                let p = &b.tactics.as_ref().unwrap().parties;
                assert_eq!((p.all.len(), p.all[0].strength, p.workers.len(), p.army), (1, 2, 0, None), "{map}");
            }
            g.spawn_unit(2, worker, at(2));
            g.spawn_unit(1, worker, twin(at(2)));
            settle_both(&mut g, &mut bots);
            let told = [0, 1].map(|i| bots[i].tactics.as_ref().unwrap().parties.workers[0]);
            assert_eq!((twin(told[0].0), told[0].1), told[1], "{map}: alike from both ends");
            assert_eq!(told[0].1, 3 * bots[0].intel.power[worker], "{map}: and in full");
        }
    }

    /// The first side with its first main building and more of them at `more`, `workers` at each
    /// of the first two, and so many marines come to each of those. Gives the bases, and which
    /// workers are at the first two.
    fn attacked_twice(g: &mut Game, bots: &mut [crate::Bot; 2], more: &[(i64, i64)], workers: usize, marines: [i32; 2]) -> (Vec<Pos>, [Vec<u32>; 2]) {
        let marine = kind(g, "marine");
        let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
        let hall = g.buildings.iter().find(|b| b.owner == 1).unwrap().kind;
        let mut bases = vec![home];
        for &(ahead, across) in more {
            let (x, y) = off(home, enemy, ahead, across).tile();
            g.add_building(hall, 1, x, y, true);
            bases.push(g.building_center(g.buildings.last().unwrap()));
        }
        let worker = (0..g.units.len()).find(|&k| g.units[k].faction == g.player(1).faction && !g.units[k].gather.is_empty()).unwrap();
        while g.jobs.keys().filter(|&&id| g.world.unit(id).is_some_and(|u| u.owner == 1)).count() < 2 * workers {
            let id = g.spawn_unit(1, worker, off(home, enemy, 4, 0));
            g.jobs.insert(id, Resource::Matter);
        }
        // (Till they've been put to work.)
        (0..2 * TICKS_PER_SECOND).for_each(|_| g.step());
        let mut ours = [Vec::new(), Vec::new()];
        let all: Vec<u32> = g.world.units.iter().filter(|u| u.owner == 1 && g.jobs.contains_key(&u.id)).map(|u| u.id).collect();
        for (i, &id) in all.iter().enumerate() {
            let base = bases[i % 2];
            g.world.unit_mut(id).unwrap().pos = Pos::new(base.x + 3 * TILE, base.y + (i as i32 / 2 - workers as i32 / 2) * TILE / 2);
            ours[i % 2].push(id);
        }
        for (base, n) in bases.iter().zip(marines) {
            row(g, 2, marine, |i| Pos::new(base.x + 6 * TILE, base.y + (i - n / 2) * TILE), n);
        }
        settle_both(g, bots);
        (bases, ours)
    }

    /// With enemies at two bases at once the workers at both are told of them. (Those at the one
    /// the army wasn't answering mined on till they were dead.)
    #[test]
    fn the_workers_at_every_base_are_warned() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (_, ours) = attacked_twice(&mut g, &mut bots, &[(34, 0)], 3, [5, 5]);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        // (Asked one second, answered the next: `workers_tried`.)
        t.warn_workers(&mut g, intel);
        t.warn_workers(&mut g, intel);
        let ours: Vec<u32> = ours.concat();
        assert!(ours.len() >= 4 && ours.iter().all(|id| t.fighting_workers.contains(id) || t.fleeing_workers.contains(id)), "{:?} and {:?} of {ours:?}, told of {:?}", t.fighting_workers, t.fleeing_workers, t.parties.workers);
    }

    /// Where they can beat who's come, the workers at each base fight those at theirs: how many
    /// it takes at one doesn't go by how many fight at the other, and whoever's done with an
    /// enemy goes for the next one there. (With the workers at the first base fighting, those at
    /// the second mined on, and then walked over to the first.)
    #[test]
    fn the_workers_at_every_base_fight_those_who_come_to_it() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (bases, ours) = attacked_twice(&mut g, &mut bots, &[(34, 0)], 10, [2, 1]);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        assert_eq!(t.parties.workers.len(), 2);
        let there = |g: &Game, t: &Tactics, i: usize| {
            let fight: Vec<u32> = ours[i].iter().copied().filter(|id| t.fighting_workers.contains(id)).collect();
            let sent = |id: &u32| matches!(g.fighter(*id).map(|f| &f.order), Some(Order::AttackMove(p)) if p.dist(bases[i]) < 12 * T);
            assert!(!fight.is_empty() && fight.iter().all(sent), "base {i}: {:?}", fight.iter().map(|id| g.fighter(*id).map(|f| f.order.clone())).collect::<Vec<_>>());
            fight.len()
        };
        t.warn_workers(&mut g, intel);
        t.warn_workers(&mut g, intel);
        let first = [0, 1].map(|i| there(&g, t, i));
        assert!(first[0] > first[1], "more where there's more to fight: {first:?}");
        for id in t.fighting_workers.clone() {
            g.order_stop_units(&[id]);
        }
        t.warn_workers(&mut g, intel);
        assert_eq!([0, 1].map(|i| there(&g, t, i)), first, "those who've nothing left to do go for the next at their own base");
    }

    /// A fight tried for the workers at one base isn't an answer for those at another, when the
    /// army turns to that one in between: they're asked about anew.
    #[test]
    fn workers_go_by_a_fight_at_their_own_base() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (_, ours) = attacked_twice(&mut g, &mut bots, &[(34, 0)], 10, [2, 1]);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        let told = t.parties.workers.clone();
        assert_eq!(told.len(), 2);
        // (The army's at the first of them, then at the second.)
        for (n, one, joined) in [(1, 0, 0), (2, 1, 0), (3, 1, 1)] {
            t.parties.workers = vec![told[one]];
            t.warn_workers(&mut g, intel);
            let out = [0, 1].map(|i| ours[i].iter().filter(|id| t.fighting_workers.contains(id)).count().min(1));
            assert_eq!(out, [0, joined], "second {n}");
        }
    }

    /// With nowhere to run to, the workers join in against what they'd beat, those nearest it
    /// first and the same ones from both ends, and mine on when they'd only die at it. (Ten
    /// went for two whose shots burst, and were dead in five seconds.)
    #[test]
    fn workers_join_in_only_if_it_goes_well() {
        for map in EVEN {
            for (foe, n, join) in [("marine", 1, true), ("firebat", 4, false)] {
                let (mut g, mut bots, twin) = begun(map, [0, 0]);
                let (home, enemy, foe) = (bots[0].intel.home, bots[0].intel.enemy_home, kind(&g, foe));
                let worker = g.world.units[0].kind;
                let there: Vec<u32> = g.world.units.iter().map(|u| u.id).collect();
                for id in there {
                    g.world.despawn(id);
                    g.fighters.remove(&id);
                    g.jobs.remove(&id);
                }
                for i in 0..8 {
                    let at = off(home, enemy, 3 + i / 3, i % 3 - 1);
                    for (side, at) in [(1, at), (2, twin(at))] {
                        let id = g.spawn_unit(side, worker, at);
                        g.jobs.insert(id, Resource::Matter);
                    }
                }
                for i in 0..n {
                    let at = off(home, enemy, 8, i - n / 2);
                    g.spawn_unit(2, foe, at);
                    g.spawn_unit(1, foe, twin(at));
                }
                // (Only what's come is at home: each side's own are at the other's.)
                settle_both(&mut g, &mut bots);
                let out: Vec<Vec<Pos>> = bots
                    .iter_mut()
                    .map(|b| {
                        let t = b.tactics.as_mut().unwrap();
                        assert_eq!(t.parties.workers.len(), 1, "{map}");
                        // (Asked one second, answered the next.)
                        t.warn_workers(&mut g, &b.intel);
                        assert!(t.fighting_workers.is_empty(), "{map}: not before it's been tried");
                        t.warn_workers(&mut g, &b.intel);
                        assert!(t.fleeing_workers.is_empty(), "{map}: there's nowhere to run to");
                        let mut out = places(&g, &t.fighting_workers.iter().copied().collect::<Vec<_>>());
                        out.sort_by_key(|p| (p.dist(b.intel.home), b.intel.frame.key(*p)));
                        out
                    })
                    .collect();
                assert_eq!(!out[0].is_empty(), join, "{map}: {} of eight against {n}", out[0].len());
                assert!(out[0].len() < 8, "{map}: no more than it takes");
                assert_eq!(out[0].iter().map(|p| twin(*p)).collect::<Vec<_>>(), out[1], "{map}: alike from both ends");
            }
        }
    }

    /// Workers who run from what's come to their base don't run to one that's attacked as well,
    /// if there's another.
    #[test]
    fn workers_flee_to_a_base_thats_left_alone() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (bases, ours) = attacked_twice(&mut g, &mut bots, &[(34, 0), (4, 24)], 3, [6, 6]);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        t.warn_workers(&mut g, intel);
        t.warn_workers(&mut g, intel);
        for id in ours.concat() {
            assert!(t.fleeing_workers.contains(&id));
            let Some(Order::Move(to)) = g.fighter(id).map(|f| f.order.clone()) else { panic!("it's not on its way") };
            assert!(to.dist(bases[2]) < 6 * T, "to {:?}, of {:?}", to.tile(), bases.iter().map(|b| b.tile()).collect::<Vec<_>>());
        }
    }

    /// A party that's out of sight a moment keeps its number and its guards, and one that beats
    /// its guards isn't sent the same again: it's the army's.
    #[test]
    fn a_party_that_beats_its_guards_is_the_armys() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (marine, foe) = (kind(&g, "marine"), kind(&g, "firebat"));
        let home = bots[0].intel.home;
        for i in 0..12 {
            g.spawn_unit(1, marine, Pos::new(home.x + (i % 4) * TILE, home.y + 14 * TILE + (i / 4) * TILE));
        }
        let it = g.spawn_unit(2, foe, Pos::new(home.x, home.y + 7 * TILE));
        settle_both(&mut g, &mut bots);
        let t = |bots: &[crate::Bot; 2]| bots[0].tactics.as_ref().unwrap().parties.all[0].clone();
        let first = t(&bots);
        assert!(first.guarded && first.ids.contains(&it));
        // Its guards die, one after another: it counts for more each time.
        let mut sent = 0;
        while t(&bots).guarded {
            let guard = bots[0].tactics.as_ref().unwrap().jobs.on(Job::Guard(first.no))[0];
            let was = t(&bots).whole();
            g.world.despawn(guard);
            g.fighters.remove(&guard);
            settle_both(&mut g, &mut bots);
            assert_eq!(t(&bots).no, first.no);
            assert!(t(&bots).whole() > was);
            sent += 1;
            assert!(sent < 8, "{sent} guards one after another");
        }
        assert!(sent >= 1 && bots[0].tactics.as_ref().unwrap().parties.army.is_some());
    }

    /// Two parties that come together are one from that second: nobody stands by where the other
    /// was. Its guards are the army's again, unless they're sent at the one it has joined.
    #[test]
    fn a_party_that_joins_another_is_no_party_of_its_own() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (marine, foe) = (kind(&g, "marine"), kind(&g, "firebat"));
        let home = bots[0].intel.home;
        for i in 0..40 {
            g.spawn_unit(1, marine, Pos::new(home.x + (i % 10) * TILE, home.y + (i / 10) * TILE));
        }
        g.spawn_unit(2, foe, Pos::new(home.x - 8 * TILE, home.y));
        let other = g.spawn_unit(2, foe, Pos::new(home.x + 8 * TILE, home.y));
        settle_both(&mut g, &mut bots);
        let parties = |bots: &[crate::Bot; 2]| bots[0].tactics.as_ref().unwrap().parties.all.clone();
        assert!(parties(&bots).len() == 2 && parties(&bots).iter().all(|p| p.guarded), "{:?}", parties(&bots));
        g.world.unit_mut(other).unwrap().pos = Pos::new(home.x - 8 * TILE, home.y + TILE);
        g.world.tick += TICKS_PER_SECOND as u64;
        settle_both(&mut g, &mut bots);
        let all = parties(&bots);
        assert!(all.len() == 1 && all[0].ids.len() == 2 && all[0].guarded, "{all:?}");
        let t = bots[0].tactics.as_ref().unwrap();
        assert_eq!(t.jobs.those(|j| matches!(j, Job::Guard(_))), t.jobs.on(Job::Guard(all[0].no)));
    }

    /// With the army away attacking, one of the enemy's that comes to look and leaves again
    /// isn't followed home, by its guards or by the reserve.
    #[test]
    fn nobody_follows_a_scout_across_the_map() {
        for foe in ["zergling", "scv"] {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let (ours, foe) = (kind(&g, "vulture"), kind(&g, foe));
            let homes = [bots[0].intel.home, bots[1].intel.home];
            // (The army's off to one side of the way it leaves by, and meets nobody.)
            let away = off(homes[0], homes[1], 40, 30);
            let army: Vec<u32> = (0..20).map(|i| g.spawn_unit(1, ours, Pos::new(away.x + (i % 5) * TILE, away.y + (i / 5) * TILE))).collect();
            let at_home: Vec<u32> = (0..4).map(|i| g.spawn_unit(1, ours, Pos::new(homes[0].x + i * TILE, homes[0].y + 6 * TILE))).collect();
            let it = g.spawn_unit(2, foe, off(homes[0], homes[1], 9, 5));
            bots[1].tactics = None;
            let t = bots[0].tactics.as_mut().unwrap();
            t.mode = Mode::Attack;
            t.army = army.into_iter().collect();
            let (mut guards, mut farthest, mut left) = (0, 0, 0);
            for n in 0..30 * TICKS_PER_SECOND {
                if n == 3 * TICKS_PER_SECOND {
                    g.order_move_units(&[it], homes[1]);
                }
                // (They'd bring it down before long: it's made whole again each tick.)
                let Some(u) = g.world.unit(it) else { break };
                (left, g.fighters.get_mut(&it).unwrap().hp) = (u.pos.dist(homes[0]) / T, g.max_hp(u.kind));
                crate::matches::step(&mut g, &mut bots);
                let t = bots[0].tactics.as_ref().unwrap();
                guards = guards.max(at_home.iter().filter(|&&id| t.guards_at(id).is_some()).count());
                farthest = farthest.max(at_home.iter().filter(|id| !t.army.contains(id)).map(|&id| g.world.unit(id).unwrap().pos.dist(homes[0]) / T).max().unwrap_or(0));
            }
            assert!(guards > 0 && guards < 4, "{guards} guards");
            assert!(left > 60, "it got away: {left} tiles");
            assert!(farthest < 40, "one of ours followed it {farthest} tiles");
        }
    }

    /// Guards that have been after a quick one round the base for some seconds, and got no
    /// nearer, let it be for a while, and nobody else is sent after it; once it shoots at
    /// something they're after it again.
    #[test]
    fn a_chase_that_gains_nothing_is_given_up() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let homes = [bots[0].intel.home, bots[1].intel.home];
        let (marine, vulture) = (kind(&g, "marine"), kind(&g, "vulture"));
        let ids: Vec<u32> = (0..40).map(|i| g.spawn_unit(1, marine, off(homes[0], homes[1], -3 - i / 8, i % 8 - 4))).collect();
        let spy = g.spawn_unit(2, vulture, off(homes[0], homes[1], 6, 0));
        let guards = |bots: &[crate::Bot; 2]| bots[0].tactics.as_ref().unwrap().jobs.those(|j| matches!(j, Job::Guard(_))).len();
        let mut had = 0;
        let second = |g: &mut Game, bots: &mut [crate::Bot; 2]| {
            // (It keeps its distance, whatever they do; and nobody gets anywhere.)
            for (n, &id) in ids.iter().enumerate() {
                g.world.units.iter_mut().find(|u| u.id == id).unwrap().pos = off(homes[0], homes[1], -3 - n as i64 / 8, n as i64 % 8 - 4);
            }
            g.world.tick += TICKS_PER_SECOND as u64;
            settle_both(g, bots);
        };
        for s in 0..CHASE + 3 {
            second(&mut g, &mut bots);
            had = had.max(guards(&bots));
            assert!(s >= CHASE || guards(&bots) > 0, "they're after it: {s} s, {:?}", bots[0].tactics.as_ref().unwrap().parties);
        }
        assert!(had > 0 && guards(&bots) == 0, "they've given up");
        second(&mut g, &mut bots);
        let t = bots[0].tactics.as_ref().unwrap();
        assert!(guards(&bots) == 0 && t.parties.army.is_none() && t.parties.workers.is_empty(), "nor is it anybody else's");
        g.fighters.iter_mut().find(|f| f.0 == &spy).unwrap().1.cooldowns[0] = 5;
        second(&mut g, &mut bots);
        assert!(guards(&bots) > 0, "it's shooting: they're after it again");
        // And they stay after it between one shot and the next, however many there are.
        for s in 1..4 * CHASE {
            g.fighters.iter_mut().find(|f| f.0 == &spy).unwrap().1.cooldowns[0] = if s % 4 == 0 { 5 } else { 0 };
            second(&mut g, &mut bots);
            assert!(guards(&bots) > 0, "{s} s after its first shot");
        }
    }
}
